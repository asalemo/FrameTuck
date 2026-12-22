// FrameTuck optional CUDA worker. Input is paired luma planes, reference first.
// Model v0.6.1 uses only luma. libvmaf requires GPU extractors after CUDA import.
#include <libvmaf/libvmaf.h>
#include <libvmaf/libvmaf_cuda.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#ifdef _WIN32
#include <io.h>
#include <fcntl.h>
#endif
#define CHECK(f) do {int status=(f);if(status){fprintf(stderr,"%s: %d\n",#f,status);return 1;}}while(0)
static int measure(int w,int h,int sub,int framed);
int main(int argc,char **argv){
 if(argc!=4 && (argc!=5 || strcmp(argv[4],"--session")))return 2;
 int w=atoi(argv[1]),h=atoi(argv[2]),sub=atoi(argv[3]);
 if(w<16||h<16||w>8192||h>8192||sub<1||sub>12)return 2;
#ifdef _WIN32
 _setmode(_fileno(stdin),_O_BINARY);
#endif
 if(argc==4)return measure(w,h,sub,0);
 // Retain one reference to the primary context. Per-clip VMAF models,
 // buffers, scores and temporal motion history must remain independent.
 VmafContext *owner=NULL;
 VmafCudaState *primary=NULL;
 CHECK(vmaf_init(&owner,(VmafConfiguration){.log_level=VMAF_LOG_LEVEL_ERROR}));
 CHECK(vmaf_cuda_state_init(&primary,(VmafCudaConfiguration){0}));
 CHECK(vmaf_cuda_import_state(owner,primary));
 for(;;){
   int marker=getc(stdin);
   if(marker==EOF)break;
   if(marker!='S')return 3;
   CHECK(measure(w,h,sub,1));
   fflush(stdout);
 }
 CHECK(vmaf_close(owner));
 return ferror(stdin)?3:0;
}
static int measure(int w,int h,int sub,int framed){
 VmafContext *v=NULL;
 VmafModel *model=NULL;
 VmafCudaState *gpu=NULL;
 VmafConfiguration cfg={.log_level=VMAF_LOG_LEVEL_ERROR,.n_subsample=sub};
 CHECK(vmaf_init(&v,cfg));
 CHECK(vmaf_cuda_state_init(&gpu,(VmafCudaConfiguration){0}));
 CHECK(vmaf_cuda_import_state(v,gpu));
 VmafModelConfig opts={0};
 CHECK(vmaf_model_load(&model,&opts,"vmaf_v0.6.1"));
 CHECK(vmaf_use_features_from_model(v,model));
 unsigned n=0;
 for(;;){
   int start=getc(stdin);
   if(framed){
     if(start==0)break;
     if(start!=1 || n>=48)return 3;
   }else{
     if(start==EOF)break;
     if(ungetc(start,stdin)==EOF)return 3;
   }
   VmafPicture pics[2]={0};
   for(int i=0;i<2;i++){
     VmafPicture *p=&pics[i];
     CHECK(vmaf_picture_alloc(p,VMAF_PIX_FMT_YUV420P,8,w,h));
     for(int y=0;y<h;y++)
       if(fread((unsigned char*)p->data[0]+y*p->stride[0],1,w,stdin)!=(size_t)w)return 3;
   }
   CHECK(vmaf_read_pictures(v,&pics[0],&pics[1],n));
   ++n;
 }
 if(!n||ferror(stdin))return 3;
 CHECK(vmaf_read_pictures(v,NULL,NULL,0));
 double score;
 CHECK(vmaf_score_pooled(v,model,VMAF_POOL_METHOD_MEAN,&score,0,n-1));
 vmaf_model_destroy(model);
 CHECK(vmaf_close(v));
 if(!isfinite(score))return 4;
 printf("CUDA %u %.8f\n",n,score);
 return 0;
}
