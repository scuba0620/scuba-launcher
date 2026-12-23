// DLSS 5 neural rendering at a part of the picture's size (`crate::nr::scale`), compiled on demand (`cs_5_1`).
//
// "down" makes the picture the model is shown at its working size, in the picture's own encoding. "lay" puts the
// model's answer on the full picture as a change of each channel:
//
//     result = (original + K) * (given + K) / (shown + K) - K
//
// with `shown` what the model was shown and `given` what it gave, both enlarged. Where the model changed nothing the
// picture stays as it was, with the detail the small one does not have; near black the change is added as it is.
//
// The resolve and its limit are VIctory Suspect 2.0.0's (its `nr/shader.hlsl`; resolution scaling by Jx275), without
// that shader's display encoding: here the model runs on the upscaled picture before the title's tone mapping, as the
// engine has it. GPL-3.0-or-later.

cbuffer Params : register(b0) {
    uint g_lay;   // 0 down, 1 lay
    uint g_full_w;
    uint g_full_h;
    uint g_work_w;
    uint g_work_h;
    float g_most; // the most a pixel's light is raised, as a factor
};

Texture2D<float4> g_full : register(t0);  // the picture
Texture2D<float4> g_shown : register(t1); // lay: what the model was shown
Texture2D<float4> g_given : register(t2); // lay: what the model gave
RWTexture2D<float4> g_out : register(u0);
SamplerState g_linear : register(s0);

static const float3 LUMA = float3(0.2126, 0.7152, 0.0722);
static const float K = 0.05;

float3 finite_or(float3 v, float3 other) {
    return float3(isfinite(v.x) ? v.x : other.x, isfinite(v.y) ? v.y : other.y, isfinite(v.z) ? v.z : other.z);
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint2 at = id.xy;
    if (g_lay == 0) {
        if (at.x >= g_work_w || at.y >= g_work_h) {
            return;
        }
        // Four bilinear taps cover the pixel's footprint, up to four pixels a side.
        float2 full = float2(g_full_w, g_full_h);
        float2 span = full / float2(g_work_w, g_work_h);
        float2 centre = (float2(at) + 0.5) * span;
        float3 sum = 0.0;
        [unroll] for (int i = 0; i < 4; ++i) {
            float2 tap = float2((i & 1) != 0 ? 0.25 : -0.25, (i & 2) != 0 ? 0.25 : -0.25) * span;
            sum += finite_or(g_full.SampleLevel(g_linear, (centre + tap) / full, 0).rgb, 0.0);
        }
        g_out[at] = float4(sum * 0.25, 1.0);
        return;
    }
    if (at.x >= g_full_w || at.y >= g_full_h) {
        return;
    }
    float4 source = g_full.Load(int3(at, 0));
    float2 uv = (float2(at) + 0.5) / float2(g_full_w, g_full_h);
    float3 shown = max(g_shown.SampleLevel(g_linear, uv, 0).rgb, 0.0);
    float3 given = max(g_given.SampleLevel(g_linear, uv, 0).rgb, 0.0);
    float3 before = max(source.rgb, 0.0);
    float3 result = (before + K) * (given + K) / (shown + K) - K;
    float was = dot(before, LUMA);
    float now = dot(max(result, 0.0), LUMA);
    float most = was * g_most + 0.02;
    if (now > most) {
        result *= most / now;
    }
    // Colour below zero, which the model does not see, stays.
    result = max(result, 0.0) + min(source.rgb, 0.0);
    g_out[at] = float4(finite_or(result, source.rgb), source.a);
}