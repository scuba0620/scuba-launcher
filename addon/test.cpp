#define WIDL_EXPLICIT_AGGREGATE_RETURNS
#include <windows.h>
#include <d3d12.h>
#include <cstdio>
#include <cstdint>
#include <cstdlib>
#include <cmath>
#include <vector>
#include <algorithm>
static uint16_t half(float f){uint32_t x;memcpy(&x,&f,4);uint32_t s=(x>>16)&0x8000;int e=((x>>23)&255)-112;uint32_t m=x&0x7fffff;if(((x>>23)&255)==255)return s|0x7c00|(m?0x200:0);if(e>=31)return s|0x7bff;if(e<=0){if(e<-10)return s;m|=0x800000;return s|(m>>(14-e));}return s|(e<<10)|(m>>13);}
static float unhalf(uint16_t h){int e=(h>>10)&31;float m=h&1023;float v=e==0?ldexpf(m,-24):e==31?(m?NAN:INFINITY):ldexpf(1024+m,e-25);return h&0x8000?-v:v;}
#define CHK(x) do{HRESULT hr_=(x);if(FAILED(hr_)){printf("FAIL %s %08lx\n",#x,(long)hr_);exit(1);}}while(0)
typedef uint32_t(*A)(void**);typedef uint32_t(*C)(void*,int,void*,void**);typedef uint32_t(*E)(void*,void*,void*,void*);typedef ID3D12Resource*(*L)(float*);
int main(int c,char**v){
  float scale=c>1?atof(v[1]):1;const UINT W=640,H=360;int N=c>2?atoi(v[2]):6;
  HMODULE ng=LoadLibraryA("_nvngx.dll");if(!LoadLibraryA("mods\\scuba-dlss5.dll")){printf("no mod %lu\n",GetLastError());return 1;}
  Sleep(1500);A al=(A)GetProcAddress(ng,"NVSDK_NGX_D3D12_AllocateParameters");C cr=(C)GetProcAddress(ng,"NVSDK_NGX_D3D12_CreateFeature");E ev=(E)GetProcAddress(ng,"NVSDK_NGX_D3D12_EvaluateFeature");L la=(L)GetProcAddress(ng,"MockLast");
  ID3D12Device*d;CHK(D3D12CreateDevice(0,D3D_FEATURE_LEVEL_11_0,__uuidof(ID3D12Device),(void**)&d));
  ID3D12CommandQueue*q;D3D12_COMMAND_QUEUE_DESC qd={};CHK(d->CreateCommandQueue(&qd,__uuidof(ID3D12CommandQueue),(void**)&q));
  ID3D12CommandAllocator*ca;CHK(d->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT,__uuidof(ID3D12CommandAllocator),(void**)&ca));
  ID3D12GraphicsCommandList*l;CHK(d->CreateCommandList(0,D3D12_COMMAND_LIST_TYPE_DIRECT,ca,0,__uuidof(ID3D12GraphicsCommandList),(void**)&l));
  ID3D12Fence*f;CHK(d->CreateFence(0,D3D12_FENCE_FLAG_NONE,__uuidof(ID3D12Fence),(void**)&f));UINT64 fv=0;
  auto run=[&]{CHK(l->Close());ID3D12CommandList*x=l;q->ExecuteCommandLists(1,&x);q->Signal(f,++fv);while(f->GetCompletedValue()<fv)Sleep(1);ca->Reset();CHK(l->Reset(ca,0));};
  auto mk=[&](DXGI_FORMAT fm,D3D12_RESOURCE_STATES s){D3D12_HEAP_PROPERTIES h={};h.Type=D3D12_HEAP_TYPE_DEFAULT;D3D12_RESOURCE_DESC r={};r.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;r.Width=W;r.Height=H;r.DepthOrArraySize=1;r.MipLevels=1;r.Format=fm;r.SampleDesc.Count=1;r.Flags=D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;ID3D12Resource*o;CHK(d->CreateCommittedResource(&h,D3D12_HEAP_FLAG_NONE,&r,s,0,__uuidof(ID3D12Resource),(void**)&o));return o;};
  auto buf=[&](UINT64 n,D3D12_HEAP_TYPE t,D3D12_RESOURCE_STATES s){D3D12_HEAP_PROPERTIES h={};h.Type=t;D3D12_RESOURCE_DESC r={};r.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;r.Width=n;r.Height=1;r.DepthOrArraySize=1;r.MipLevels=1;r.SampleDesc.Count=1;r.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;ID3D12Resource*o;CHK(d->CreateCommittedResource(&h,D3D12_HEAP_FLAG_NONE,&r,s,0,__uuidof(ID3D12Resource),(void**)&o));return o;};
  auto mv=[&](ID3D12Resource*r,D3D12_RESOURCE_STATES a,D3D12_RESOURCE_STATES b){D3D12_RESOURCE_BARRIER x={};x.Transition.pResource=r;x.Transition.StateBefore=a;x.Transition.StateAfter=b;l->ResourceBarrier(1,&x);};
  const D3D12_RESOURCE_STATES SR=(D3D12_RESOURCE_STATES)(D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE|D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),UA=D3D12_RESOURCE_STATE_UNORDERED_ACCESS,CD=D3D12_RESOURCE_STATE_COPY_DEST,CS=D3D12_RESOURCE_STATE_COPY_SOURCE;
  std::vector<float> src(W*H*4);
  for(UINT y=0;y<H;y++)for(UINT x=0;x<W;x++){float*p=&src[(y*W+x)*4];float b=0.02f*powf(200.f,x/(float)W);p[0]=b*(0.6f+0.4f*sinf(y*.05f));p[1]=b*(0.6f+0.4f*sinf(y*.05f+2));p[2]=b*(0.6f+0.4f*sinf(y*.05f+4));p[3]=.5f;
    if((x-500.)*(x-500.)+(y-90.)*(y-90.)<400)p[0]=p[1]=p[2]=800;if(x<40&&y<40)p[0]=p[1]=p[2]=0;for(int k=0;k<3;k++)p[k]*=scale;}
  src[(200*W+300)*4]=NAN;src[(200*W+310)*4+1]=INFINITY;src[(200*W+320)*4+2]=-5;
  UINT pitch=W*8;pitch=(pitch+255)&~255u;ID3D12Resource*up=buf(pitch*H,D3D12_HEAP_TYPE_UPLOAD,D3D12_RESOURCE_STATE_GENERIC_READ),*rb=buf(pitch*H,D3D12_HEAP_TYPE_READBACK,CD),*rs=buf(((W*4+255)&~255u)*H,D3D12_HEAP_TYPE_READBACK,CD);
  uint8_t*m;CHK(up->Map(0,0,(void**)&m));for(UINT y=0;y<H;y++)for(UINT x=0;x<W*4;x++)((uint16_t*)(m+y*pitch))[x]=half(src[y*W*4+x]);up->Unmap(0,0);
  ID3D12Resource*col=mk(DXGI_FORMAT_R16G16B16A16_FLOAT,CD),*out=mk(DXGI_FORMAT_R16G16B16A16_FLOAT,CD);
  auto loc=[&](ID3D12Resource*r,DXGI_FORMAT fm,UINT w,UINT h,UINT pt){D3D12_TEXTURE_COPY_LOCATION z={};z.pResource=r;if(pt){z.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;z.PlacedFootprint.Footprint={fm,w,h,1,pt};}return z;};
  void*P=0,*hnd=0;al(&P);auto vt=*(void***)P;auto su=(void(*)(void*,const char*,unsigned))vt[4];auto sr=(void(*)(void*,const char*,void*))vt[1];auto sf=(void(*)(void*,const char*,float))vt[6];
  su(P,"DLSSNR.Width",W);su(P,"DLSSNR.Height",H);printf("create %08x\n",cr(l,18,P,&hnd));
  for(int i=0;i<N;i++){
    if(getenv("PRESS")&&*getenv("PRESS")){int a=atoi(getenv("PRESS"));if(i==a||i==a+4){HWND w=CreateWindowA("STATIC","t",WS_VISIBLE|WS_POPUP,0,0,50,50,0,0,0,0);SetForegroundWindow(w);keybd_event(VK_F2,0,0,0);Sleep(60);}if(i==a+1||i==a+5){keybd_event(VK_F2,0,KEYEVENTF_KEYUP,0);Sleep(60);}}
    if(i){mv(col,SR,CD);mv(out,UA,CD);}
    auto a=loc(up,DXGI_FORMAT_R16G16B16A16_FLOAT,W,H,pitch),b=loc(col,(DXGI_FORMAT)0,0,0,0),o=loc(out,(DXGI_FORMAT)0,0,0,0);l->CopyTextureRegion(&b,0,0,0,&a,0);if(!getenv("GARBAGE"))l->CopyTextureRegion(&o,0,0,0,&a,0);mv(col,CD,SR);mv(out,CD,UA);
    sr(P,"DLSSNR.Color",col);sr(P,"DLSSNR.Output",out);for(auto s:{"Color","Output"}){char k[64];sprintf(k,"DLSSNR.%sSubrectWidth",s);su(P,k,W);sprintf(k,"DLSSNR.%sSubrectHeight",s);su(P,k,H);}sf(P,"DLSSNR.LocalToneStrength",.5f);
    uint32_t r=ev(l,hnd,P,0);if(r!=1)printf("eval %08x\n",r);run();}
  float lv[4];ID3D12Resource*seen=la(lv);D3D12_RESOURCE_DESC sd;seen->GetDesc(&sd);
  mv(out,UA,CS);auto a=loc(out,(DXGI_FORMAT)0,0,0,0),b=loc(rb,DXGI_FORMAT_R16G16B16A16_FLOAT,W,H,pitch);l->CopyTextureRegion(&b,0,0,0,&a,0);
  UINT sp=((UINT)sd.Width*4+255)&~255u;if(sd.Format==28){mv(seen,UA,CS);auto x=loc(seen,(DXGI_FORMAT)0,0,0,0),y=loc(rs,sd.Format,(UINT)sd.Width,sd.Height,sp);l->CopyTextureRegion(&y,0,0,0,&x,0);}
  run();CHK(rb->Map(0,0,(void**)&m));
  double worst=0;int bad=0;std::vector<double> g;for(UINT y=0;y<H;y++)for(UINT x=0;x<W;x++)for(int k=0;k<4;k++){float s=src[(y*W+x)*4+k],o=unhalf(((uint16_t*)(m+y*pitch))[x*4+k]);if(!std::isfinite(o)||o<0){bad++;continue;}if(!std::isfinite(s)||s<=0)continue;if(k==3){if(fabs(o-.5)>.01)bad++;continue;}double r=o/s;if(s>0.01*scale)g.push_back(r),worst=std::max(worst,fabs(r-1));}
  std::sort(g.begin(),g.end());printf("mode seen: format %d width %d tone %.2f skin %.2f\n",(int)lv[2],(int)lv[3],lv[0],lv[1]);
  printf("output/original: p1 %.3f median %.3f p99 %.3f, largest difference %.4f, bad pixels %d\n",g[g.size()/100],g[g.size()/2],g[g.size()*99/100],worst,bad);
  // BUCKETS=1: how much of its brightness, and of its dullest colour, each level of light keeps
  if(getenv("BUCKETS")){std::vector<double> lum[16],hue[16];
    for(UINT y=0;y<H;y++)for(UINT x=0;x<W;x++){float*a4=&src[(y*W+x)*4];uint16_t*b4=(uint16_t*)(m+y*pitch)+x*4;double ms=0,mo=0,least=1e9;bool ok=true;
      for(int k=0;k<3;k++){double i=a4[k],o=unhalf(b4[k]);if(!std::isfinite(i)||i<=0)ok=false;ms=std::max(ms,i);mo=std::max(mo,o);if(i>0)least=std::min(least,o/i);}
      if(!ok)continue;int n=std::min(15,std::max(0,(int)(log2(ms/scale/0.02)*1.0)));lum[n].push_back(mo/ms);hue[n].push_back(least);}
    for(int n=0;n<16;n++)if(lum[n].size()>50){auto mid=[](std::vector<double>&v){std::sort(v.begin(),v.end());return v[v.size()/2];};printf("light %8.2f: keeps %.3f, dullest colour %.3f\n",0.02*pow(2,n),mid(lum[n]),mid(hue[n]));}}
  if(sd.Format==28){uint8_t*z;CHK(rs->Map(0,0,(void**)&z));double t=0;int cl=0,n=0;for(UINT y=0;y<sd.Height;y++)for(UINT x=0;x<sd.Width;x++)for(int k=0;k<3;k++){int w=z[y*sp+x*4+k];t+=w;cl+=w>=254;n++;}printf("picture DLSS 5 got: %ux%u, mean %.1f/255, clipped %.2f%%\n",(unsigned)sd.Width,sd.Height,t/n,100.*cl/n);}
}
