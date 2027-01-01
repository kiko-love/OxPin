// Optional CPU inference for compact ruled tables. Only the package-installed
// library is eligible, and no inference runtime is loaded at process startup.
#include <stdbool.h>
#include <stddef.h>
#ifdef OXPIN_ORT
#include <dlfcn.h>
#include <onnxruntime_c_api.h>
#include <stdlib.h>
#include <string.h>
typedef struct {
    void *lib;
    const OrtApi *api;
    OrtEnv *env;
    OrtSession *session;
    OrtMemoryInfo *memory;
    OrtAllocator *allocator;
    char *input, *output;
} Reader;

void ox_reader_free(Reader *r) {
    const OrtApi *a=r->api;
    if(r->input) r->allocator->Free(r->allocator,r->input);
    if(r->output) r->allocator->Free(r->allocator,r->output);
    if(r->memory) a->ReleaseMemoryInfo(r->memory);
    if(r->session) a->ReleaseSession(r->session);
    if(r->env) a->ReleaseEnv(r->env);
    if(r->lib) dlclose(r->lib);
    free(r);
}
#define CHECK(call) do { OrtStatus *err=a->call; if(err){a->ReleaseStatus(err);goto fail;} } while(0)
Reader *ox_reader_open(const void *data, size_t len) {
    Reader *r=calloc(1,sizeof *r);
    if(!r)return NULL;
    OrtSessionOptions *opt=NULL;
    r->lib=dlopen("/usr/lib/oxpin/libonnxruntime.so",RTLD_NOW|RTLD_LOCAL);
    if(!r->lib)goto fail;
    const OrtApiBase *(*get_base)(void)=dlsym(r->lib,"OrtGetApiBase");
    if(!get_base)goto fail;
    const OrtApi *a=r->api=get_base()->GetApi(ORT_API_VERSION);
    if(!a)goto fail;
    CHECK(CreateEnv(ORT_LOGGING_LEVEL_ERROR,"OxPin",&r->env));
    CHECK(CreateSessionOptions(&opt));
    CHECK(SetIntraOpNumThreads(opt,2));
    CHECK(AddSessionConfigEntry(opt,"session.intra_op.allow_spinning","0"));
    CHECK(SetSessionGraphOptimizationLevel(opt,ORT_ENABLE_ALL));
    CHECK(CreateSessionFromArray(r->env,data,len,opt,&r->session));
    CHECK(CreateCpuMemoryInfo(OrtArenaAllocator,OrtMemTypeDefault,&r->memory));
    CHECK(GetAllocatorWithDefaultOptions(&r->allocator));
    CHECK(SessionGetInputName(r->session,0,r->allocator,&r->input));
    CHECK(SessionGetOutputName(r->session,0,r->allocator,&r->output));
    a->ReleaseSessionOptions(opt);
    return r;
fail:
    if(opt)r->api->ReleaseSessionOptions(opt);
    ox_reader_free(r);
    return NULL;
}
bool ox_reader_run(Reader *r,float *input,size_t width,float *out,size_t count) {
    const OrtApi *a=r->api;
    const int64_t shape[]={1,3,48,(int64_t)width};
    const char *x=r->input,*y=r->output;
    OrtValue *tensor=NULL,*value=NULL;
    OrtTensorTypeAndShapeInfo *info=NULL;
    ONNXTensorElementDataType type;
    size_t n=0;
    void *data=NULL;
    bool ok=false;
    CHECK(CreateTensorWithDataAsOrtValue(r->memory,input,width*144*sizeof(float),shape,4,
                                         ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,&tensor));
    const OrtValue *src=tensor;
    CHECK(Run(r->session,NULL,&x,&src,1,&y,1,&value));
    CHECK(GetTensorTypeAndShape(value,&info));
    CHECK(GetTensorElementType(info,&type));
    CHECK(GetTensorShapeElementCount(info,&n));
    if(type!=ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT || n!=count)goto fail;
    CHECK(GetTensorMutableData(value,&data));
    memcpy(out,data,n*sizeof(float));
    ok=true;
fail:
    if(info)a->ReleaseTensorTypeAndShapeInfo(info);
    if(value)a->ReleaseValue(value);
    if(tensor)a->ReleaseValue(tensor);
    return ok;
}
#else
void *ox_reader_open(const void *data,size_t len){return NULL;}
void ox_reader_free(void *r){}
bool ox_reader_run(void *r,float *input,size_t width,float *out,size_t count){return false;}
#endif
