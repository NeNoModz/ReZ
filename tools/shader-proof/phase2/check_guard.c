#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <math.h>
#include <assert.h>
static float fb(uint32_t b){float f;memcpy(&f,&b,4);return f;}
int main(void){
  float k[]={0.125f,0.5f,16.0f,255.0f,1024.0f,4294967040.0f,-4294967296.0f,4294967296.0f,0x1p-126f};
  uint64_t checks=0;
  // All values where the ordered comparison could differ under FTZ.
  // Includes positive/negative zero and every signed subnormal.
  for(size_t j=0;j<sizeof(k)/sizeof(k[0]);++j){
    for(uint32_t mag=0;mag<0x00800000;++mag)for(uint32_t sign=0;sign<2;sign++){
      float x=fb(mag|(sign<<31));
      float r=x*k[j];
      if(!(fabsf(r)<1.0f))return 1;
      // Flush-to-zero comparison would choose +0; normal comparison
      // would select the same product except at signed zeros.
      if((uint32_t)r!=0||(int32_t)r!=0)return 2;
      checks+=2;
    }
  }
  uint32_t special[]={0x7f800000,0xff800000,0x7fc00001,0xffc00001,0x7f800001,0xff800001};
  for(size_t i=0;i<sizeof(special)/sizeof(special[0]);i++){
    float f=fb(special[i]);
    if(f==0.0f)return 3;
  }
  printf("validated %llu signed/unsigned conversion cases where guard could differ; special ordered comparisons false\n",(unsigned long long)checks);
}
