// Shared with the build-checked bodyshape pose hook. Only the equipped ped's
// skeleton is touched. Capture a stable standing pose before lift; never use
// a hard-coded animation dictionary or write into the game's clip assets.
struct ArmorPose {
    uintptr_t obj=0, buf=0;
    int n=0, count=0, mode=0;
    int slots[24]{};
    float base[24][8]{};
    bool captured=false;
    float pitch=0, bank=0;
};
static ArmorPose g_armorPose;
static std::atomic<uintptr_t> g_armorTarget{0};
static SRWLOCK g_armorPoseLock=SRWLOCK_INIT;
static void armorPoseWork(uintptr_t skel){
    auto& a=g_armorPose;
    if(!a.mode||skel!=a.obj)return;
    auto buf=*reinterpret_cast<uintptr_t*>(skel);
    int n=*reinterpret_cast<int32_t*>(skel+0x1D8);
    if(buf!=a.buf||n!=a.n)return;
    if(a.mode==1){
        float sample[24][8]{};
        for(int i=0;i<a.count;++i){
            auto* d=reinterpret_cast<float*>(buf+size_t(a.slots[i])*48);
            for(int j=0;j<8;++j)if(!std::isfinite(d[j]))return;
            float len=d[0]*d[0]+d[1]*d[1]+d[2]*d[2]+d[3]*d[3];
            if(len<.8f||len>1.2f)return;
            memcpy(sample[i],d,32);
        }
        memcpy(a.base,sample,sizeof sample);a.captured=true;return;
    }
    if(!a.captured)return;
    for(int i=0;i<a.count;++i){
        auto* d=reinterpret_cast<float*>(buf+size_t(a.slots[i])*48);
        memcpy(d,a.base[i],32);
        if(i==0){
            // Tilt the visual root, leaving the collision body upright.
            float p=a.pitch*.5f,b=a.bank*.5f;
            float x[4]={sinf(p),0,0,cosf(p)},y[4]={0,sinf(b),0,cosf(b)},q[4],out[4];
            qmul(x,y,q);qmul(q,a.base[0],out);memcpy(d,out,16);
        }
    }
    reinterpret_cast<UpdateFn>(g_base+kSkelUpdate)(skel);
}
static void armorPoseCallback(uintptr_t skel){
    if(skel!=g_armorTarget.load(std::memory_order_acquire)||g_poseFault.load()||!TryAcquireSRWLockExclusive(&g_armorPoseLock))return;
    __try {armorPoseWork(skel);}
    __finally {ReleaseSRWLockExclusive(&g_armorPoseLock);}
}
