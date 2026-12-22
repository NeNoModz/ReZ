bool armorPoseSet(const Ped& ped,int mode,float pitch,float bank,float blend,float clock){
#if defined(_WIN32) && defined(_MSC_VER)
    if(mode==0||mode==3){
        g_armorTarget.store(0,std::memory_order_release);
        AcquireSRWLockExclusive(&g_armorPoseLock);
        if(mode==0)g_armorPose=ArmorPose{};
        else g_armorPose.mode=0;
        ReleaseSRWLockExclusive(&g_armorPoseLock);
        return true;
    }
    static double retry=0,bindRetry=0;
    if(!check()||!g_poseWhy.empty()||g_poseFault.load()){
        if(util::now()>=retry){retry=util::now()+5;util::log("armor pose v2: unavailable: %s fault=%d",g_poseWhy.c_str(),int(g_poseFault.load()));}
        return false;
    }
    if(!g_poseOk){
        if(util::now()<retry)return false;
        retry=util::now()+5;
        std::string why=installHook(H_POSE);
        if(!why.empty()){util::log("armor pose v2 hook: %s",why.c_str());return false;}
        attach(H_POSE,&poseCallback);g_poseOk=true;
    }
    Skel s;
    if(!openSkel(uintptr_t(metaped::pedObject(ped)),s)){
        g_armorTarget.store(0,std::memory_order_release);
        if(util::now()>=retry){retry=util::now()+5;util::log("armor pose v2: no checked skeleton");}
        return false;
    }
    AcquireSRWLockExclusive(&g_armorPoseLock);
    auto& a=g_armorPose;
    if(a.obj!=s.obj||a.n!=s.n||a.count!=s.count){
        a=ArmorPose{};
        if(mode==1&&util::now()>=bindRetry){
            bindRetry=util::now()+.5;
            const char* names[]={"skel_root","skel_pelvis","skel_spine0","skel_spine1","skel_spine2","skel_spine3",
              "skel_neck_1","skel_head","skel_l_clavicle","skel_r_clavicle","skel_l_upperarm","skel_r_upperarm",
              "skel_l_forearm","skel_r_forearm","skel_l_hand","skel_r_hand","skel_l_thigh","skel_r_thigh",
              "skel_l_calf","skel_r_calf","skel_l_foot","skel_r_foot","skel_l_toe0"};
            int count=0;
            for(int j=0;j<23;++j){
                int bone=boneIndex(s.obj,names[j]);int slot=slotOf(s,bone);
                for(int k=0;k<j;++k)if(slot>=0&&a.slots[k]==slot)slot=-1;
                a.slots[j]=slot;a.bones[j]=bone;a.parents[j]=bone>=0?parentOf(s,bone):-1;
                if(slot>=0)++count;
            }
            const int chains[4][2]={{10,12},{11,13},{16,18},{17,19}};
            for(int k=0;k<4;++k){
                const int u=chains[k][0],v=chains[k][1];
                // Only permit descendants connected by the checked donor hierarchy.
                int parent=a.parents[v];
                for(int depth=0;parent>=0&&parent<int(s.count)&&depth<8;++depth){
                    if(parent==a.bones[u]){a.chainBound[k]=true;break;}
                    const int next=parentOf(s,parent);if(next==parent)break;parent=next;
                }
            }
            bool ready=a.slots[0]>=0&&a.slots[10]>=0&&a.slots[11]>=0&&a.slots[16]>=0&&a.slots[17]>=0&&count>=14;
            util::log("armor pose v2: slots=%d root=%d arms=%d/%d legs=%d/%d",count,a.slots[0],a.slots[10],a.slots[11],a.slots[16],a.slots[17]);
            if(ready){a.obj=s.obj;a.buf=s.buf;a.n=s.n;a.count=s.count;}
        }
    }
    a.mode=a.obj&&(mode==1||a.captured)?mode:0;
    a.pitch=pitch;a.bank=bank;a.blend=blend;a.clock=clock;
    bool ready=a.captured&&a.obj!=0&&a.reject==0;
    static double nextDiag=0;
    if(util::now()>=nextDiag){
        nextDiag=util::now()+1;
        util::log("armor pose v2.1: mode=%d bound=%d captured=%d callbacks=%u samples=%u reject=%d bone=%d adaptive=%d applied=%u fallback=%u",mode,int(a.obj!=0),int(ready),a.callbacks,a.samples,a.reject,a.rejectBone,int(a.adaptiveReady),a.adaptiveApplied,a.adaptiveFallback);
    }
    g_armorTarget.store(a.mode?a.obj:0,std::memory_order_release);
    ReleaseSRWLockExclusive(&g_armorPoseLock);
    return ready;
#else
    return false;
#endif
}
