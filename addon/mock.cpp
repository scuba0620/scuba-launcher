#define WIDL_EXPLICIT_AGGREGATE_RETURNS
#include <windows.h>
#include <d3d12.h>
#include <d3dcompiler.h>
#include <map>
#include <string>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
struct P; struct V{char t; uint64_t v;};
struct P{void**vt; std::map<std::string,V> m;};
#define SET(n,T,c) static void n(P*p,const char*k,T v){V x{c,0};memcpy(&x.v,&v,sizeof v);p->m[k]=x;}
SET(sp,void*,'p') SET(s12,void*,'r') SET(s11,void*,'1') SET(si,int,'i') SET(su,unsigned,'u') SET(sd,double,'d') SET(sf,float,'f') SET(sl,uint64_t,'l')
#define GET(n,T,cs) static uint32_t n(P*p,const char*k,T*o){auto i=p->m.find(k);if(i==p->m.end()||!strchr(cs,i->second.t))return 0xBAD00005;memcpy(o,&i->second.v,sizeof(T));return 1;}
GET(gp,void*,"p") GET(g12,void*,"r") GET(g11,void*,"1") GET(gi,int,"iu") GET(gu,unsigned,"iu") GET(gd,double,"d") GET(gf,float,"f") GET(gl,uint64_t,"l")
static void rs(P*){}
static void* vt[17]={(void*)sp,(void*)s12,(void*)s11,(void*)si,(void*)su,(void*)sd,(void*)sf,(void*)sl,(void*)gp,(void*)g12,(void*)g11,(void*)gi,(void*)gu,(void*)gd,(void*)gf,(void*)gl,(void*)rs};
#define X extern "C" __declspec(dllexport)
static ID3D12RootSignature*root;static ID3D12PipelineState*pso;static ID3D12DescriptorHeap*heap;static UINT step,n;
static ID3D12Resource*lastc;static float lastv[4];
X ID3D12Resource* MockLast(float*v){memcpy(v,lastv,16);return lastc;}
X uint32_t NVSDK_NGX_D3D12_AllocateParameters(P**o){*o=new P{vt,{}};return 1;}
X uint32_t NVSDK_NGX_D3D12_DestroyParameters(P*p){delete p;return 1;}
X uint32_t NVSDK_NGX_D3D12_CreateFeature(void*,int f,P*p,void**h){if(f!=18)return 0xBAD00002;unsigned*d=new unsigned[2];gu(p,"DLSSNR.Width",d);gu(p,"DLSSNR.Height",d+1);*h=d;return 1;}
X uint32_t NVSDK_NGX_D3D12_ReleaseFeature(void*){return 1;}
X uint32_t NVSDK_NGX_D3D12_EvaluateFeature(ID3D12GraphicsCommandList*l,unsigned*h,P*p,void*){
  ID3D12Resource*c=0,*o=0;g12(p,"DLSSNR.Color",(void**)&c);g12(p,"DLSSNR.Output",(void**)&o);
  unsigned w=0,hh=0;gu(p,"DLSSNR.ColorSubrectWidth",&w);gu(p,"DLSSNR.ColorSubrectHeight",&hh);
  D3D12_RESOURCE_DESC cd,od;c->GetDesc(&cd);o->GetDesc(&od);
  if(w!=h[0]||hh!=h[1]||cd.Width<w||od.Width<w){printf("MOCK size mismatch %u %u %u\n",w,h[0],(unsigned)cd.Width);return 0xBAD00005;}
  lastc=c;gf(p,"DLSSNR.LocalToneStrength",lastv);gf(p,"DLSSNR.SkinStructureStrength",lastv+1);lastv[2]=cd.Format;lastv[3]=w;
  ID3D12Device*d;l->GetDevice(__uuidof(ID3D12Device),(void**)&d);
  if(!pso){
    float g=getenv("MOCKGAIN")?atof(getenv("MOCKGAIN")):1;char src[600];
    sprintf(src,"Texture2D<float4> A:register(t0);RWTexture2D<float4> B:register(u0);[numthreads(8,8,1)]void main(uint3 i:SV_DispatchThreadID){float4 c=A.Load(int3(i.xy,0));B[i.xy]=float4(saturate(c.rgb*%f),1);}",g);
    ID3DBlob*b,*e;HRESULT r=D3DCompile(src,strlen(src),0,0,0,"main","cs_5_0",0,0,&b,&e);if(FAILED(r)){printf("mock compile\n");return 0xBAD00001;}
    D3D12_DESCRIPTOR_RANGE q[2]={{D3D12_DESCRIPTOR_RANGE_TYPE_SRV,1,0,0,0},{D3D12_DESCRIPTOR_RANGE_TYPE_UAV,1,0,0,1}};
    D3D12_ROOT_PARAMETER rp={};rp.ParameterType=D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;rp.DescriptorTable={2,q};
    D3D12_ROOT_SIGNATURE_DESC rd={1,&rp,0,0,D3D12_ROOT_SIGNATURE_FLAG_NONE};ID3DBlob*s;D3D12SerializeRootSignature(&rd,D3D_ROOT_SIGNATURE_VERSION_1,&s,0);
    d->CreateRootSignature(0,s->GetBufferPointer(),s->GetBufferSize(),__uuidof(ID3D12RootSignature),(void**)&root);
    D3D12_COMPUTE_PIPELINE_STATE_DESC pd={};pd.pRootSignature=root;pd.CS={b->GetBufferPointer(),b->GetBufferSize()};d->CreateComputePipelineState(&pd,__uuidof(ID3D12PipelineState),(void**)&pso);
    D3D12_DESCRIPTOR_HEAP_DESC hd={D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,128,D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,0};d->CreateDescriptorHeap(&hd,__uuidof(ID3D12DescriptorHeap),(void**)&heap);step=d->GetDescriptorHandleIncrementSize(hd.Type);}
  D3D12_CPU_DESCRIPTOR_HANDLE ch;D3D12_GPU_DESCRIPTOR_HANDLE gh;heap->GetCPUDescriptorHandleForHeapStart(&ch);heap->GetGPUDescriptorHandleForHeapStart(&gh);
  UINT at=(n++%64)*2;ch.ptr+=at*step;gh.ptr+=at*step;d->CreateShaderResourceView(c,0,ch);ch.ptr+=step;d->CreateUnorderedAccessView(o,0,0,ch);
  l->SetDescriptorHeaps(1,&heap);l->SetComputeRootSignature(root);l->SetPipelineState(pso);l->SetComputeRootDescriptorTable(0,gh);l->Dispatch((w+7)/8,(hh+7)/8,1);return 1;}
