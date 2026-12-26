// scuba-dlss5: gives DLSS 5 neural rendering a normally exposed SDR picture (engines built on LMB 0.8.1).
// The engine passes DLSS 5 the raw scene-linear HDR image. This mod hooks NGX's CreateFeature and
// EvaluateFeature, meters and exposes the picture, runs DLSS 5 on an sRGB copy, and puts only
// its changes back on the HDR image. Any failure leaves the game's own picture.
#define WIDL_EXPLICIT_AGGREGATE_RETURNS
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <d3d12.h>
#include <d3dcompiler.h>
#include <cstdint>
#include <cstdio>
#include <cstdarg>
#include <cstring>
#include <cmath>
#include <map>
#include <string>
#include <vector>
#include "minhook/include/MinHook.h"
#include "shaders.h"

typedef uint32_t (*CreateFn)(void* list, int feature, void* params, void** handle);
typedef uint32_t (*EvalFn)(void* list, const void* handle, const void* params, const void* progress);
typedef uint32_t (*ReleaseFn)(void* handle);
typedef uint32_t (*AllocFn)(void** params);
typedef uint32_t (*DestroyFn)(void* params);

static CreateFn realCreate; static EvalFn realEval; static ReleaseFn realRelease;
static AllocFn ngxAlloc; static DestroyFn ngxDestroy;
static HMODULE self;
static wchar_t iniPath[MAX_PATH], logPath[MAX_PATH];

static void say(const char* f, ...) {
    static int lines = 0;
    if (++lines > 400) return;
    FILE* out = _wfopen(logPath, L"a");
    if (!out) return;
    SYSTEMTIME t; GetLocalTime(&t);
    fprintf(out, "%02d:%02d:%02d  ", t.wHour, t.wMinute, t.wSecond);
    va_list a; va_start(a, f); vfprintf(out, f, a); va_end(a);
    fputc('\n', out); fclose(out);
}

struct Options {
    bool enabled = true, exact = false; float scale = 1.0f, key = 0.18f, strength = 1.0f, maxGain = 2.5f, rate = 0.06f, lights = 0.95f;
    int toggleKey = VK_F2; bool sound = true;
    int style = 0; float intensity = 1, structure = 1, tone = 0, skin = -1;
};
static Options opt;
static FILETIME iniTime;
static bool keyOff; // switched off with the toggle key
static float iniNumber(const wchar_t* name, float d, float lo, float hi) {
    wchar_t b[64]; GetPrivateProfileStringW(L"dlss5", name, L"", b, 64, iniPath);
    if (!b[0]) return d;
    wchar_t* end; float v = (float)wcstod(b, &end);
    if (end == b || !std::isfinite(v)) return d;
    return v < lo ? lo : v > hi ? hi : v;
}
static void readOptions(bool first) {
    WIN32_FILE_ATTRIBUTE_DATA a;
    if (!GetFileAttributesExW(iniPath, GetFileExInfoStandard, &a)) return;
    if (!first && CompareFileTime(&a.ftLastWriteTime, &iniTime) == 0) return;
    iniTime = a.ftLastWriteTime;
    Options d, o;
    o.enabled = iniNumber(L"enabled", 1, 0, 1) >= 0.5f;
    o.exact = iniNumber(L"use_these_dlss5_settings", 0, 0, 1) >= 0.5f;
    o.scale = first ? iniNumber(L"resolution", d.scale, 0.33f, 1) : opt.scale;
    o.key = iniNumber(L"brightness", d.key, 0.03f, 0.6f);
    o.strength = iniNumber(L"strength", d.strength, 0, 1);
    o.maxGain = iniNumber(L"max_change", d.maxGain, 1, 8);
    o.lights = iniNumber(L"keep_lights", 1, 0, 1) >= 0.5f ? d.lights : 0;
    int fkey = (int)iniNumber(L"toggle_key", 2, 0, 24);
    o.toggleKey = fkey ? VK_F1 + fkey - 1 : 0;
    o.sound = iniNumber(L"toggle_sound", 1, 0, 1) >= 0.5f;
    o.style = (int)iniNumber(L"style", 0, 0, 2);
    o.intensity = iniNumber(L"intensity", d.intensity, 0, 1);
    o.structure = iniNumber(L"structure", d.structure, 0, 1);
    o.tone = iniNumber(L"tone", d.tone, 0, 1);
    o.skin = iniNumber(L"skin", d.skin, -1, 1);
    opt = o;
    keyOff = false;
    say("settings: enabled=%d resolution=%.2f brightness=%.2f strength=%.2f max_change=%.1f keep_lights=%d own=%d style=%d intensity=%.2f structure=%.2f tone=%.2f skin=%.2f",
        o.enabled, o.scale, o.key, o.strength, o.maxGain, o.lights > 0, o.exact, o.style, o.intensity, o.structure, o.tone, o.skin);
}

// ---- NGX parameter maps: vtable slots, as the engine's dlss.rs finds them ----
struct Slots { int setU32, setI32, setF32, setRes, getU32, getI32, getF32, getRes; };
static const Slots kReverse = {4, 3, 6, 1, 12, 11, 14, 9}, kDeclared = {3, 4, 1, 6, 11, 12, 9, 14};
static const Slots* slots;
template <class F> static F slot(const void* p, int i) { return (F)(*(void***)p)[i]; }
static void setU(const void* p, const char* n, uint32_t v) { slot<void (*)(const void*, const char*, uint32_t)>(p, slots->setU32)(p, n, v); }
static void setI(const void* p, const char* n, int v) { slot<void (*)(const void*, const char*, int)>(p, slots->setI32)(p, n, v); }
static void setF(const void* p, const char* n, float v) { slot<void (*)(const void*, const char*, float)>(p, slots->setF32)(p, n, v); }
static void setR(const void* p, const char* n, void* v) { slot<void (*)(const void*, const char*, void*)>(p, slots->setRes)(p, n, v); }
static bool good(uint32_t r) { return (r & 0xFFF00000u) != 0xBAD00000u; }
static bool getRaw(const void* p, int i, const char* n, uint64_t& v) {
    v = 0; return good(slot<uint32_t (*)(const void*, const char*, uint64_t*)>(p, i)(p, n, &v));
}
static uint32_t getU(const void* p, const char* n, uint32_t d) { uint64_t v; return getRaw(p, slots->getU32, n, v) ? (uint32_t)v : d; }
static void* getR(const void* p, const char* n) { uint64_t v; return getRaw(p, slots->getRes, n, v) ? (void*)v : nullptr; }
static bool findSlots() {
    if (slots) return true;
    for (const Slots* s : {&kReverse, &kDeclared}) {
        void* p = nullptr;
        if (!good(ngxAlloc(&p)) || !p) return false;
        slots = s;
        setI(p, "scuba.probe.i32", -7); setF(p, "scuba.probe.f32", 2.5f);
        uint64_t i = 0, f = 0; float want = 2.5f; uint32_t bits; memcpy(&bits, &want, 4);
        bool ok = getRaw(p, s->getI32, "scuba.probe.i32", i) && (int)(uint32_t)i == -7
               && getRaw(p, s->getF32, "scuba.probe.f32", f) && (uint32_t)f == bits;
        ngxDestroy(p);
        if (ok) return true;
        slots = nullptr;
    }
    return false;
}

// ---- D3D12 objects ----
struct Constants { uint32_t full[2], model[2]; float key, rate, strength, maxGain; uint32_t reset; float minExp, maxExp, lights; };
static_assert(sizeof(Constants) == 48, "constants");
static ID3D12Device* device; static ID3D12RootSignature* root; static ID3D12PipelineState *psoMeter, *psoEncode, *psoApply, *psoCopy;
static ID3D12DescriptorHeap* heap; static UINT step; static ID3D12Resource* meter;
static ID3D12Resource *sdrIn, *nrOut; static uint32_t madeSize[2];
static const UINT kSets = 64, kPerSet = 12;
static uint64_t frames; static bool freshMeter = true, failed;
static std::vector<std::pair<uint64_t, IUnknown*>> retired;
struct Dim { uint32_t w, h; };
static std::map<const void*, Dim> features;
static const D3D12_RESOURCE_STATES kRead = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;

static bool stop(const char* what, HRESULT hr) { failed = true; say("FAILED: %s (0x%08lx); DLSS 5 is skipped", what, (unsigned long)hr); return false; }

static ID3D12PipelineState* pipeline(const char* pass) {
    typedef HRESULT(WINAPI * Compile)(LPCVOID, SIZE_T, LPCSTR, const D3D_SHADER_MACRO*, ID3DInclude*, LPCSTR, LPCSTR, UINT, UINT, ID3DBlob**, ID3DBlob**);
    HMODULE m = LoadLibraryExW(L"d3dcompiler_47.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    Compile f = m ? (Compile)(void*)GetProcAddress(m, "D3DCompile") : nullptr;
    if (!f) { stop("d3dcompiler_47.dll", E_FAIL); return nullptr; }
    D3D_SHADER_MACRO macros[] = {{pass, "1"}, {nullptr, nullptr}};
    ID3DBlob *code = nullptr, *errors = nullptr;
    HRESULT hr = f(kShaderSource, strlen(kShaderSource), pass, macros, nullptr, "main", "cs_5_0", D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &code, &errors);
    if (FAILED(hr)) { say("%s: %s", pass, errors ? (char*)errors->GetBufferPointer() : "?"); stop("shader compile", hr); return nullptr; }
    if (errors) errors->Release();
    D3D12_COMPUTE_PIPELINE_STATE_DESC d = {};
    d.pRootSignature = root; d.CS = {code->GetBufferPointer(), code->GetBufferSize()};
    ID3D12PipelineState* p = nullptr;
    hr = device->CreateComputePipelineState(&d, __uuidof(ID3D12PipelineState), (void**)&p);
    code->Release();
    if (FAILED(hr)) stop("pipeline", hr);
    return p;
}

static ID3D12Resource* resource(const D3D12_RESOURCE_DESC& d) {
    D3D12_HEAP_PROPERTIES h = {}; h.Type = D3D12_HEAP_TYPE_DEFAULT;
    ID3D12Resource* r = nullptr;
    HRESULT hr = device->CreateCommittedResource(&h, D3D12_HEAP_FLAG_NONE, &d,
        d.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER ? D3D12_RESOURCE_STATE_COMMON : D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
        nullptr, __uuidof(ID3D12Resource), (void**)&r);
    if (FAILED(hr)) stop("texture or buffer", hr);
    return r;
}

static bool prepare(ID3D12GraphicsCommandList* list) {
    if (failed) return false;
    if (device) return true;
    ID3D12Device* dev = nullptr;
    HRESULT hr = list->GetDevice(__uuidof(ID3D12Device), (void**)&dev);
    if (FAILED(hr) || !dev) return stop("device", hr);
    device = dev;
    D3D12_DESCRIPTOR_RANGE srv = {D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 3, 0, 0, 0}, uav = {D3D12_DESCRIPTOR_RANGE_TYPE_UAV, 1, 0, 0, 0};
    D3D12_ROOT_PARAMETER p[4] = {};
    p[0].ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS; p[0].Constants.Num32BitValues = 12;
    p[1].ParameterType = D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE; p[1].DescriptorTable = {1, &srv};
    p[2].ParameterType = D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE; p[2].DescriptorTable = {1, &uav};
    p[3].ParameterType = D3D12_ROOT_PARAMETER_TYPE_UAV; p[3].Descriptor.ShaderRegister = 1;
    D3D12_STATIC_SAMPLER_DESC s = {};
    s.Filter = D3D12_FILTER_MIN_MAG_MIP_LINEAR;
    s.AddressU = s.AddressV = s.AddressW = D3D12_TEXTURE_ADDRESS_MODE_CLAMP;
    s.ComparisonFunc = D3D12_COMPARISON_FUNC_NEVER; s.MaxLOD = D3D12_FLOAT32_MAX;
    D3D12_ROOT_SIGNATURE_DESC rd = {4, p, 1, &s, D3D12_ROOT_SIGNATURE_FLAG_NONE};
    typedef HRESULT(WINAPI * Serialize)(const D3D12_ROOT_SIGNATURE_DESC*, D3D_ROOT_SIGNATURE_VERSION, ID3DBlob**, ID3DBlob**);
    HMODULE d3d = GetModuleHandleW(L"d3d12.dll");
    Serialize ser = d3d ? (Serialize)(void*)GetProcAddress(d3d, "D3D12SerializeRootSignature") : nullptr;
    if (!ser) return stop("d3d12.dll", E_FAIL);
    ID3DBlob *blob = nullptr, *err = nullptr;
    hr = ser(&rd, D3D_ROOT_SIGNATURE_VERSION_1, &blob, &err);
    if (FAILED(hr)) return stop("root signature text", hr);
    hr = device->CreateRootSignature(0, blob->GetBufferPointer(), blob->GetBufferSize(), __uuidof(ID3D12RootSignature), (void**)&root);
    blob->Release();
    if (FAILED(hr)) return stop("root signature", hr);
    if (!(psoMeter = pipeline("PASS_METER")) || !(psoEncode = pipeline("PASS_ENCODE")) || !(psoApply = pipeline("PASS_APPLY")) || !(psoCopy = pipeline("PASS_COPY"))) return false;
    D3D12_DESCRIPTOR_HEAP_DESC hd = {D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, kSets * kPerSet, D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, 0};
    hr = device->CreateDescriptorHeap(&hd, __uuidof(ID3D12DescriptorHeap), (void**)&heap);
    if (FAILED(hr)) return stop("descriptor heap", hr);
    step = device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
    D3D12_RESOURCE_DESC b = {}; b.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER; b.Width = 256; b.Height = 1; b.DepthOrArraySize = 1;
    b.MipLevels = 1; b.SampleDesc.Count = 1; b.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR; b.Flags = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
    if (!(meter = resource(b))) return false;
    say("ready: shaders compiled, objects made");
    return true;
}

static bool textures(uint32_t w, uint32_t h) {
    if (sdrIn && madeSize[0] == w && madeSize[1] == h) return true;
    for (ID3D12Resource** r : {&sdrIn, &nrOut}) if (*r) { retired.push_back({frames, *r}); *r = nullptr; }
    D3D12_RESOURCE_DESC d = {}; d.Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D; d.Width = w; d.Height = h; d.DepthOrArraySize = 1;
    d.MipLevels = 1; d.Format = DXGI_FORMAT_R8G8B8A8_UNORM; d.SampleDesc.Count = 1; d.Flags = D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
    if (!(sdrIn = resource(d)) || !(nrOut = resource(d))) return false;
    madeSize[0] = w; madeSize[1] = h; freshMeter = true;
    return true;
}

static void move(ID3D12GraphicsCommandList* l, ID3D12Resource* r, D3D12_RESOURCE_STATES a, D3D12_RESOURCE_STATES b) {
    D3D12_RESOURCE_BARRIER x = {}; x.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    x.Transition.pResource = r; x.Transition.Subresource = 0; x.Transition.StateBefore = a; x.Transition.StateAfter = b;
    l->ResourceBarrier(1, &x);
}
static void settle(ID3D12GraphicsCommandList* l, ID3D12Resource* r) {
    D3D12_RESOURCE_BARRIER x = {}; x.Type = D3D12_RESOURCE_BARRIER_TYPE_UAV; x.UAV.pResource = r; l->ResourceBarrier(1, &x);
}

// ---- toggle key ----
static DWORD WINAPI chirp(void* on) {
    if (on) { Beep(700, 70); Beep(1050, 90); } else { Beep(700, 70); Beep(450, 90); }
    return 0;
}
static bool shown() {
    static bool down;
    bool now = false;
    if (opt.toggleKey && (GetAsyncKeyState(opt.toggleKey) & 0x8000)) {
        DWORD pid = 0; GetWindowThreadProcessId(GetForegroundWindow(), &pid);
        now = pid == GetCurrentProcessId();
    }
    if (now && !down) {
        keyOff = !keyOff;
        say("toggle key: DLSS 5 %s", keyOff ? "OFF" : "ON");
        if (opt.sound) { HANDLE t = CreateThread(nullptr, 0, chirp, keyOff ? nullptr : (void*)1, 0, nullptr); if (t) CloseHandle(t); }
    }
    down = now;
    return opt.enabled && !keyOff;
}

// ---- hooks ----
static uint32_t hookCreate(void* list, int feature, void* params, void** handle) {
    if (feature == 18 && params && list && findSlots()) {
        uint32_t w = getU(params, "DLSSNR.Width", 0), h = getU(params, "DLSSNR.Height", 0);
        readOptions(false);
        if (w && h && prepare((ID3D12GraphicsCommandList*)list)) {
            Dim m = {((uint32_t)(w * opt.scale + 0.5f) + 1) & ~1u, ((uint32_t)(h * opt.scale + 0.5f) + 1) & ~1u};
            if (opt.scale >= 0.99f) m = {w, h};
            auto size = [&](Dim d) { setU(params, "Width", d.w); setU(params, "Height", d.h); setU(params, "DLSSNR.Width", d.w); setU(params, "DLSSNR.Height", d.h); };
            size(m);
            uint32_t r = realCreate(list, feature, params, handle);
            if (good(r) && handle && *handle) {
                features[*handle] = m;
                say("DLSS 5 made: picture %ux%u, model %ux%u", w, h, m.w, m.h);
                return r;
            }
            say("DLSS 5 refused %ux%u (0x%08x); trying full size", m.w, m.h, r);
            size({w, h});
            r = realCreate(list, feature, params, handle);
            if (good(r) && handle && *handle) features[*handle] = {w, h};
            return r;
        }
        // Without the correction the picture would be blown out: the engine then goes on without DLSS 5.
        if (failed) return 0xBAD00001u;
    }
    return realCreate(list, feature, params, handle);
}
static uint32_t hookRelease(void* handle) { features.erase(handle); return realRelease(handle); }

static uint32_t hookEval(void* listp, const void* handle, const void* params, const void* progress) {
    auto it = features.find(handle);
    if (it == features.end() || !slots) return realEval(listp, handle, params, progress);
    ID3D12GraphicsCommandList* l = (ID3D12GraphicsCommandList*)listp;
    ID3D12Resource* color = (ID3D12Resource*)getR(params, "DLSSNR.Color");
    ID3D12Resource* output = (ID3D12Resource*)getR(params, "DLSSNR.Output");
    if (frames % 60 == 0) readOptions(false);
    frames++;
    for (size_t i = 0; i < retired.size();) {
        if (frames - retired[i].first > 300) { retired[i].second->Release(); retired.erase(retired.begin() + i); } else i++;
    }
    // A refusal: the engine leaves the game's picture as it is and stops DLSS 5 for this run.
    if (!color || !output || failed) return 0xBAD00001u;
    D3D12_RESOURCE_DESC cd, od; color->GetDesc(&cd); output->GetDesc(&od);
    if (cd.Format != DXGI_FORMAT_R16G16B16A16_FLOAT && cd.Format != DXGI_FORMAT_R11G11B10_FLOAT) {
        static bool said; if (!said) { said = true; say("the picture is format %d, not linear HDR; DLSS 5 is skipped", cd.Format); }
        return 0xBAD00001u;
    }
    Dim m = it->second;
    const bool on = shown();
    if (on && !textures(m.w, m.h)) return 0xBAD00001u;

    UINT set = (UINT)(frames % kSets) * kPerSet;
    D3D12_CPU_DESCRIPTOR_HANDLE c0; D3D12_GPU_DESCRIPTOR_HANDLE g0;
    heap->GetCPUDescriptorHandleForHeapStart(&c0); heap->GetGPUDescriptorHandleForHeapStart(&g0);
    auto cpu = [&](UINT i) { D3D12_CPU_DESCRIPTOR_HANDLE x = {c0.ptr + SIZE_T(set + i) * step}; return x; };
    auto gpu = [&](UINT i) { D3D12_GPU_DESCRIPTOR_HANDLE x = {g0.ptr + UINT64(set + i) * step}; return x; };
    auto srv = [&](UINT i, ID3D12Resource* r, DXGI_FORMAT f) {
        D3D12_SHADER_RESOURCE_VIEW_DESC d = {}; d.Format = f; d.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2D;
        d.Shader4ComponentMapping = D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING; d.Texture2D.MipLevels = 1;
        device->CreateShaderResourceView(r, &d, cpu(i));
    };
    auto uav = [&](UINT i, ID3D12Resource* r, DXGI_FORMAT f) {
        D3D12_UNORDERED_ACCESS_VIEW_DESC d = {}; d.Format = f; d.ViewDimension = D3D12_UAV_DIMENSION_TEXTURE2D;
        device->CreateUnorderedAccessView(r, nullptr, &d, cpu(i));
    };
    const DXGI_FORMAT sdr = DXGI_FORMAT_R8G8B8A8_UNORM;
    srv(0, color, cd.Format); srv(1, nullptr, sdr); srv(2, nullptr, sdr);     // before DLSS 5
    srv(3, color, cd.Format); srv(4, on ? sdrIn : nullptr, sdr); srv(5, on ? nrOut : nullptr, sdr); // after it
    uav(6, on ? sdrIn : nullptr, sdr); uav(7, output, od.Format);

    Constants k = {{(uint32_t)cd.Width, cd.Height}, {m.w, m.h}, opt.key, opt.rate, opt.strength, opt.maxGain, freshMeter ? 1u : 0u, 1e-3f, 1e3f, opt.lights};
    auto bind = [&](UINT s, UINT u) {
        l->SetDescriptorHeaps(1, &heap); l->SetComputeRootSignature(root);
        l->SetComputeRoot32BitConstants(0, 12, &k, 0);
        l->SetComputeRootDescriptorTable(1, gpu(s)); l->SetComputeRootDescriptorTable(2, gpu(u));
        l->SetComputeRootUnorderedAccessView(3, meter->GetGPUVirtualAddress());
    };
    if (!on) {
        // Switched off with the key: the picture goes through unchanged. At a smaller working size the engine lays
        // this answer on the full picture, so it has to be written and not only left.
        bind(0, 7);
        l->SetPipelineState(psoCopy); l->Dispatch(((UINT)cd.Width + 7) / 8, (cd.Height + 7) / 8, 1);
        settle(l, output);
        freshMeter = true;
        return 1;
    }
    settle(l, meter);
    bind(0, 6);
    l->SetPipelineState(psoMeter); l->Dispatch(1, 1, 1);
    settle(l, meter);
    l->SetPipelineState(psoEncode); l->Dispatch((m.w + 7) / 8, (m.h + 7) / 8, 1);
    D3D12_RESOURCE_STATES read = kRead;
    if (l->GetType() == D3D12_COMMAND_LIST_TYPE_DIRECT) read = (D3D12_RESOURCE_STATES)(kRead | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
    move(l, sdrIn, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, read);

    setR(params, "DLSSNR.Color", sdrIn); setR(params, "DLSSNR.Output", nrOut);
    auto rect = [&](uint32_t w, uint32_t h) {
        setU(params, "DLSSNR.ColorSubrectWidth", w); setU(params, "DLSSNR.ColorSubrectHeight", h);
        setU(params, "DLSSNR.OutputSubrectWidth", w); setU(params, "DLSSNR.OutputSubrectHeight", h);
    };
    rect(m.w, m.h);
    if (opt.exact) {
        setF(params, "DLSSNR.Intensity", opt.intensity); setF(params, "DLSSNR.LocalStructureStrength", opt.structure);
        setF(params, "DLSSNR.LocalToneStrength", opt.tone); setF(params, "DLSSNR.SkinStructureStrength", opt.skin);
        setI(params, "DLSSNR.Style", opt.style);
    }
    if (freshMeter) setI(params, "DLSSNR.Reset", 1);
    uint32_t result = realEval(listp, handle, params, progress);
    setR(params, "DLSSNR.Color", color); setR(params, "DLSSNR.Output", output);
    rect((uint32_t)cd.Width, cd.Height);
    if (good(result)) {
        settle(l, nrOut);
        move(l, nrOut, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, kRead);
        settle(l, output);
        bind(3, 7);
        l->SetPipelineState(psoApply); l->Dispatch(((UINT)cd.Width + 7) / 8, (cd.Height + 7) / 8, 1);
        settle(l, output);
        move(l, nrOut, kRead, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        static bool said; if (!said) { said = true; say("working: first picture corrected (%llux%u, format %d)", (unsigned long long)cd.Width, cd.Height, cd.Format); }
    } else {
        static bool said; if (!said) { said = true; say("DLSS 5 evaluation failed (0x%08x)", result); }
    }
    move(l, sdrIn, read, D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
    freshMeter = false;
    return result;
}

static DWORD WINAPI start(void*) {
    HMODULE ngx = nullptr;
    for (int i = 0; i < 6000 && !(ngx = GetModuleHandleW(L"_nvngx.dll")); i++) Sleep(50);
    if (!ngx) { say("_nvngx.dll was not loaded; nothing to do"); return 0; }
    ngxAlloc = (AllocFn)(void*)GetProcAddress(ngx, "NVSDK_NGX_D3D12_AllocateParameters");
    ngxDestroy = (DestroyFn)(void*)GetProcAddress(ngx, "NVSDK_NGX_D3D12_DestroyParameters");
    void* c = (void*)GetProcAddress(ngx, "NVSDK_NGX_D3D12_CreateFeature");
    void* e = (void*)GetProcAddress(ngx, "NVSDK_NGX_D3D12_EvaluateFeature");
    void* r = (void*)GetProcAddress(ngx, "NVSDK_NGX_D3D12_ReleaseFeature");
    if (!ngxAlloc || !ngxDestroy || !c || !e || !r) { say("NGX exports are missing; nothing changed"); return 0; }
    MH_STATUS s = MH_Initialize();
    if (s == MH_OK) s = MH_CreateHook(c, (void*)hookCreate, (void**)&realCreate);
    if (s == MH_OK) s = MH_CreateHook(e, (void*)hookEval, (void**)&realEval);
    if (s == MH_OK) s = MH_CreateHook(r, (void*)hookRelease, (void**)&realRelease);
    if (s == MH_OK) s = MH_EnableHook(MH_ALL_HOOKS);
    say(s == MH_OK ? "hooked NGX; waiting for DLSS 5" : "hooking failed: %s", MH_StatusToString(s));
    return 0;
}

BOOL WINAPI DllMain(HINSTANCE h, DWORD why, LPVOID) {
    if (why == DLL_PROCESS_ATTACH) {
        self = h; DisableThreadLibraryCalls(h);
        wchar_t p[MAX_PATH]; DWORD n = GetModuleFileNameW(h, p, MAX_PATH);
        if (!n || n >= MAX_PATH - 8) return TRUE;
        wchar_t* dot = wcsrchr(p, L'.'); if (dot) *dot = 0;
        swprintf(iniPath, MAX_PATH, L"%ls.ini", p); swprintf(logPath, MAX_PATH, L"%ls.log", p);
        DeleteFileW(logPath);
        say("scuba-dlss5 1.0");
        readOptions(true);
        HANDLE t = CreateThread(nullptr, 0, start, nullptr, 0, nullptr);
        if (t) CloseHandle(t);
    }
    return TRUE;
}
