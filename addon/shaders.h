#pragma once
static const char* kShaderSource = R"HLSL(
cbuffer C : register(b0) {
    uint2 fullSize; uint2 modelSize;
    float key; float rate; float strength; float maxGain;
    uint reset; float minExposure; float maxExposure; float lights;
};
Texture2D<float4> Hdr : register(t0);
Texture2D<float4> SdrIn : register(t1);
Texture2D<float4> NrOut : register(t2);
RWTexture2D<float4> Target : register(u0);
RWByteAddressBuffer Meter : register(u1);
SamplerState Lin : register(s0);

static const float KNEE = 0.6;
float3 clean(float3 c) {
    // drops NaN and negatives, bounds infinities
    c.x = (c.x > 0.0) ? min(c.x, 65000.0) : 0.0;
    c.y = (c.y > 0.0) ? min(c.y, 65000.0) : 0.0;
    c.z = (c.z > 0.0) ? min(c.z, 65000.0) : 0.0;
    return c;
}
float luma(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }
float peak(float3 c) { return max(c.x, max(c.y, c.z)); }
// Scale that takes a linear exposed colour below 1, keeping its hue. Linear up to KNEE.
float squeeze(float m) {
    if (m <= KNEE) return 1.0;
    float t = (m - KNEE) / (1.0 - KNEE);
    return (KNEE + (1.0 - KNEE) * t / (1.0 + t)) / m;
}
float enc1(float v) { return v <= 0.0031308 ? v * 12.92 : 1.055 * pow(abs(v), 1.0 / 2.4) - 0.055; }
float dec1(float v) { return v <= 0.04045 ? v / 12.92 : pow(abs((v + 0.055) / 1.055), 2.4); }
float3 enc(float3 v) { return float3(enc1(v.x), enc1(v.y), enc1(v.z)); }
float3 dec(float3 v) { return float3(dec1(v.x), dec1(v.y), dec1(v.z)); }

#ifdef PASS_METER
groupshared float sums[256];
groupshared float weights[256];
[numthreads(16, 16, 1)]
void main(uint3 id : SV_DispatchThreadID, uint gi : SV_GroupIndex) {
    float sum = 0.0, weight = 0.0;
    for (uint y = 0; y < 6; y++) {
        for (uint x = 0; x < 6; x++) {
            float2 uv = (float2(id.xy * 6 + uint2(x, y)) + 0.5) / 96.0;
            float l = luma(clean(Hdr.SampleLevel(Lin, uv, 0).rgb));
            float2 d = uv - 0.5;
            float w = 1.0 - 0.8 * saturate(dot(d, d) * 2.0);
            sum += w * log2(clamp(l, 1e-5, 1e4));
            weight += w;
        }
    }
    sums[gi] = sum;
    weights[gi] = weight;
    GroupMemoryBarrierWithGroupSync();
    if (gi == 0) {
        float s = 0.0, w = 0.0;
        for (uint i = 0; i < 256; i++) { s += sums[i]; w += weights[i]; }
        float wanted = clamp(key / exp2(s / w), minExposure, maxExposure);
        float last = asfloat(Meter.Load(0));
        float now = wanted;
        if (reset == 0 && last > 0.0) now = exp2(lerp(log2(last), log2(wanted), rate));
        Meter.Store(0, asuint(now));
    }
}
#endif

#ifdef PASS_ENCODE
float3 tapped(float2 uv, float exposure) {
    float3 c = clean(Hdr.SampleLevel(Lin, uv, 0).rgb) * exposure;
    return c * squeeze(peak(c));
}
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= modelSize.x || id.y >= modelSize.y) return;
    float exposure = asfloat(Meter.Load(0));
    float2 px = 1.0 / float2(modelSize);
    float2 uv = (float2(id.xy) + 0.5) * px;
    float3 c;
    if (modelSize.x == fullSize.x) {
        c = tapped(uv, exposure);
    } else {
        // each tap squeezed on its own, so one very bright pixel does not take over
        c = 0.25 * (tapped(uv + px * float2(-0.25, -0.25), exposure) + tapped(uv + px * float2(0.25, -0.25), exposure)
                  + tapped(uv + px * float2(-0.25, 0.25), exposure) + tapped(uv + px * float2(0.25, 0.25), exposure));
    }
    Target[id.xy] = float4(enc(saturate(c)), 1.0);
}
#endif

#ifdef PASS_APPLY
// Lamps, lit signs and beacons that DLSS 5 turned grey get their brightness and colour back (see launcher/NOTICE.md).
// Nothing darker than LIT_FROM in the picture DLSS 5 was shown is touched, and nothing is ever made darker.
static const float LIT_FROM = 0.80, LIT_FULL = 0.95;
float3 keepLights(float3 before, float3 result) {
    float3 least = before * (lights * smoothstep(LIT_FROM, LIT_FULL, enc1(min(peak(before), 1.0))));
    float3 part = result < least ? (least - result) / max(before - result, 1e-6) : 0.0;
    return lerp(result, before, saturate(peak(part)));
}
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= fullSize.x || id.y >= fullSize.y) return;
    float4 original = Hdr.Load(int3(id.xy, 0));
    float exposure = asfloat(Meter.Load(0));
    float2 uv = (float2(id.xy) + 0.5) / float2(fullSize);
    float3 given = saturate(SdrIn.SampleLevel(Lin, uv, 0).rgb);
    float3 back = saturate(NrOut.SampleLevel(Lin, uv, 0).rgb);
    // changes as small as 8-bit rounding are noise, not DLSS 5's work
    float3 diff = back - given;
    diff = sign(diff) * max(abs(diff) - 0.75 / 255.0, 0.0);
    float3 before = dec(given);
    float3 after = dec(saturate(given + diff));
    float3 x = clean(original.rgb) * exposure;
    float m = peak(x);
    float s = squeeze(m);
    float3 t = x * s;
    // very bright sources (sun, lamps) keep most of the game's own value
    float w = strength * (1.0 - 0.8 * smoothstep(3.0, 16.0, m));
    float3 moved = max(t + (after - before) * w, 0.0);
    float was = luma(t) + 0.004, is = luma(moved) + 0.004;
    float gain = is / was;
    moved *= clamp(gain, 1.0 / maxGain, maxGain) / gain;
    if (lights > 0.0) moved = keepLights(t, moved);
    float3 result = moved / (s * exposure);
    Target[id.xy] = float4(clean(result), original.a);
}
#endif

#ifdef PASS_COPY
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x < fullSize.x && id.y < fullSize.y) Target[id.xy] = Hdr.Load(int3(id.xy, 0));
}
#endif
)HLSL";
