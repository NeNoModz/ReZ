// Original animation curves, evaluated on the checked game skeleton pose hook.
// No guessed animation dictionary or clip assets. Missing required slots fail closed.
struct ArmorPose {
    uintptr_t obj=0,buf=0; int n=0,mode=0;
    int slots[23]{}, parents[23]{}, bones[23]{};
    uint32_t count=0;
    float base[23][8]{}, parentInv[23][4]{};
    bool captured=false; unsigned samples=0, callbacks=0;
    bool adaptiveReady=false,chainBound[4]{};
    unsigned adaptiveApplied=0,adaptiveFallback=0;
    rez85::flight::BodyFrame frame{};
    rez85::flight::ChainSample chain[4]{};
    int reject=0,rejectBone=-1;
    float pitch=0,bank=0,blend=0,clock=0;
};
static ArmorPose g_armorPose;
static std::atomic<uintptr_t> g_armorTarget{0};
static SRWLOCK g_armorPoseLock=SRWLOCK_INIT;
// Capture the checked neutral animation's geometry in object space. This is optional:
// keep the verified Beta 3 additive pose when any segment, parent or basis is ambiguous.
static bool armorAdaptiveCapture(ArmorPose& a,uintptr_t skel){
    using namespace rez85::flight;
    auto pos=[&](int j,Vec& result){float p[3]{};if(a.slots[j]<0||!worldPos(skel,a.bones[j],p))return false;result={p[0],p[1],p[2]};return result.finite();};
    auto rot=[&](int j,Quat& result){float q[4]{};if(a.slots[j]<0||!worldRot(skel,a.bones[j],q))return false;result={q[0],q[1],q[2],q[3]};if(!result.good())return false;result=result.normalized();return true;};
    auto qlocal=[&](int j){const float* q=a.base[j];return Quat{q[0],q[1],q[2],q[3]}.normalized();};
    auto qparent=[&](int j){const float* q=a.parentInv[j];return Quat{-q[0],-q[1],-q[2],q[3]};};
    Vec l{},r{},h{},hips{};
    if(!pos(10,l)||!pos(11,r)||!pos(7,h)||!pos(1,hips))return false;
    a.frame=bodyFrame(l,r,hips,h);if(!a.frame.valid)return false;
    const int chain[4][3]={{10,12,14},{11,13,15},{16,18,20},{17,19,21}};
    for(int k=0;k<4;++k){
        const int u=chain[k][0],v=chain[k][1],w=chain[k][2];
        Vec p{},q{},t{};Quat uq{},vq{};
        if(!a.chainBound[k]||!pos(u,p)||!pos(v,q)||!pos(w,t)||!rot(u,uq)||!rot(v,vq))return false;
        auto& c=a.chain[k];c={q-p,t-q,uq,vq,qlocal(u),qlocal(v),qparent(u),qparent(v)};
        if(!aimChain(c,c.upper,c.lower,0).valid)return false;
    }
    return true;
}
static bool armorAdaptiveApply(ArmorPose& a,uintptr_t buf){
    using namespace rez85::flight;
    if(!a.adaptiveReady)return false;
    const int joints[4][2]={{10,12},{11,13},{16,18},{17,19}};
    ChainResult result[4];
    for(int k=0;k<4;++k){
        const auto t=flightTarget(a.frame,k>=2,(k%2)!=0,a.pitch,a.bank,a.clock);
        result[k]=aimChain(a.chain[k],t.upper,t.lower,a.blend);
        if(!result[k].valid)return false; // no partially applied pose
    }
    auto write=[&](int j,Quat q){float p[]={q.x,q.y,q.z,q.w};memcpy(reinterpret_cast<void*>(buf+size_t(a.slots[j])*48),p,16);};
    for(int k=0;k<4;++k){write(joints[k][0],result[k].upper);write(joints[k][1],result[k].lower);}
    // Preserve root, pelvis, translations/scale and native wrist/ankle orientation, using a
    // modest independent head lift as the body pitches forward. No double body/root rotation.
    if(a.slots[7]>=0){
        const float* p=a.parentInv[7];const float* b=a.base[7];
        Quat inv{p[0],p[1],p[2],p[3]},base{b[0],b[1],b[2],b[3]};
        const float lift=.65f*ease(-a.pitch/1.25f)*clamp(a.blend,0,1);
        auto q=turn(inv.rotate(a.frame.right),lift).mul(base).normalized();
        if(q.good())write(7,q);
    }
    return true;
}

static void armorPoseWork(uintptr_t skel){
    auto& a=g_armorPose;
    if(!a.mode||skel!=a.obj)return;
    auto buf=*reinterpret_cast<uintptr_t*>(skel);
    int n=*reinterpret_cast<int32_t*>(skel+0x1D8);
    ++a.callbacks;
    if(n!=a.n||!buf){a.reject=1;return;}
    if(buf!=a.buf){
        if(!readable(buf,size_t(2*n+1)*48+size_t(a.count)*4)){a.reject=2;return;}
        // A new pose buffer is legitimate only if the checked slot map is identical.
        for(int i=0;i<23;++i){
            if(a.slots[i]<0)continue;
            int16_t slot=-1;
            if(!rd(buf+size_t(2*n+1)*48+size_t(a.bones[i])*2,slot)||slot!=a.slots[i]){a.reject=2;a.rejectBone=i;return;}
        }
        a.buf=buf;
    }
    a.reject=0;a.rejectBone=-1;
    if(a.mode==1){
        float sample[23][8]{}, axes[23][4]{};
        for(int i=0;i<23;++i){
            if(a.slots[i]<0)continue;
            auto* d=reinterpret_cast<float*>(buf+size_t(a.slots[i])*48);
            for(int j=0;j<8;++j)if(!std::isfinite(d[j])){a.reject=3;a.rejectBone=i;return;}
            float len=d[0]*d[0]+d[1]*d[1]+d[2]*d[2]+d[3]*d[3];
            if(len<.8f||len>1.2f){a.reject=4;a.rejectBone=i;return;}
            memcpy(sample[i],d,32);
            float q[4]={0,0,0,1};
            if(a.parents[i]>=0&&!worldRot(skel,a.parents[i],q)){a.reject=5;a.rejectBone=i;return;}
            float mag=sqrtf(q[0]*q[0]+q[1]*q[1]+q[2]*q[2]+q[3]*q[3]);
            if(!(mag>.8f&&mag<1.2f)){a.reject=6;a.rejectBone=i;return;}
            axes[i][0]=-q[0]/mag;axes[i][1]=-q[1]/mag;axes[i][2]=-q[2]/mag;axes[i][3]=q[3]/mag;
        }
        memcpy(a.base,sample,sizeof sample);memcpy(a.parentInv,axes,sizeof axes);
        a.captured=++a.samples>=3;
        if(a.captured)a.adaptiveReady=armorAdaptiveCapture(a,skel);
        return;
    }
    if(!a.captured)return;
    if(a.mode==5){
        if(armorAdaptiveApply(a,buf)){
            ++a.adaptiveApplied;
            reinterpret_cast<UpdateFn>(g_base+kSkelUpdate)(skel);
            return;
        }
        ++a.adaptiveFallback;
    }
    const float cruise=std::clamp(-a.pitch/1.22f,0.f,1.f);
    const float hover=1-cruise, b=a.blend;
    const float breathe=.025f*sinf(a.clock*3.f)*hover;
    for(int i=0;i<23;++i){
        if(a.slots[i]<0)continue;
        auto* d=reinterpret_cast<float*>(buf+size_t(a.slots[i])*48);
        float x=0,y=0;
        if(a.mode==4||a.mode==5){
            const auto angles=rez85::flight::carrierJoint(i,a.pitch,a.bank,a.clock);
            if(!angles.used)continue; // root and other channels are still native
            x=angles.x;y=angles.y;
        }else switch(i){
        case 0:x=a.pitch;y=a.bank;break; // root
        case 5:x=.06f*hover;break; // upper spine
        case 7:x=.22f*cruise;break; // head looks forward
        case 10:x=-.24f-.18f*cruise+breathe;y=.22f*hover+.09f;break;
        case 11:x=-.24f-.18f*cruise+breathe;y=-.22f*hover-.09f;break;
        case 12:case 13:x=.12f+.16f*hover;break;
        case 14:case 15:x=-.16f*hover;break;
        case 16:x=.12f*hover-.08f*cruise;y=.06f*hover;break;
        case 17:x=.12f*hover-.08f*cruise;y=-.06f*hover;break;
        case 18:case 19:x=-.25f*hover-.08f*cruise;break;
        case 20:case 21:x=.18f*hover-.12f*cruise;break;
        default:break;
        }
        // Transform anatomical/object axes into the parent frame captured at idle.
        float u[3]={1,0,0},v[3]={0,1,0},ax[3],ay[3];
        qrot(a.parentInv[i],u,ax);qrot(a.parentInv[i],v,ay);
        x*=b*.5f;y*=b*.5f;
        float qx[4]={ax[0]*sinf(x),ax[1]*sinf(x),ax[2]*sinf(x),cosf(x)};
        float qy[4]={ay[0]*sinf(y),ay[1]*sinf(y),ay[2]*sinf(y),cosf(y)},q[4],out[4];
        qmul(qx,qy,q);qmul(q,a.base[i],out);
        if(a.mode!=4&&a.mode!=5)memcpy(d,a.base[i],32);
        else {
            const float norm=sqrtf(out[0]*out[0]+out[1]*out[1]+out[2]*out[2]+out[3]*out[3]);
            if(!(norm>.8f&&norm<1.2f))continue;
            for(float& qv:out)qv/=norm;
        }
        // Only rotation on the carrier; retain the native clip's translations/scales.
        memcpy(d,out,16);
    }
    reinterpret_cast<UpdateFn>(g_base+kSkelUpdate)(skel);
}
static void armorPoseCallback(uintptr_t skel){
    if(skel!=g_armorTarget.load(std::memory_order_acquire)||g_poseFault.load()||!TryAcquireSRWLockExclusive(&g_armorPoseLock))return;
    __try {armorPoseWork(skel);}
    __finally {ReleaseSRWLockExclusive(&g_armorPoseLock);}
}
