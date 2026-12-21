bool armorPoseSet(const Ped& ped,int mode,float pitch,float bank){
#if defined(_WIN32) && defined(_MSC_VER)
    if(mode==0){
        g_armorTarget.store(0,std::memory_order_release);
        AcquireSRWLockExclusive(&g_armorPoseLock);
        g_armorPose=ArmorPose{};
        ReleaseSRWLockExclusive(&g_armorPoseLock);
        return true;
    }
    if(!check()||!g_poseWhy.empty()||g_poseFault.load())return false;
    if(!g_poseOk){
        static double retry=0;
        if(util::now()<retry)return false;
        retry=util::now()+5;
        std::string why=installHook(H_POSE);
        if(!why.empty()){util::log("armor pose hook: %s",why.c_str());return false;}
        attach(H_POSE,&poseCallback);g_poseOk=true;
    }
    Skel s;
    if(!openSkel(uintptr_t(metaped::pedObject(ped)),s))return false;
    AcquireSRWLockExclusive(&g_armorPoseLock);
    auto& a=g_armorPose;
    if(a.obj!=s.obj||a.buf!=s.buf||a.n!=s.n){
        a=ArmorPose{};
        if(mode==1){
            const char* names[]={"skel_root","skel_pelvis","skel_spine0","skel_spine1","skel_spine2","skel_spine3",
              "skel_neck_1","skel_head","skel_l_clavicle","skel_r_clavicle","skel_l_upperarm","skel_r_upperarm",
              "skel_l_forearm","skel_r_forearm","skel_l_hand","skel_r_hand","skel_l_thigh","skel_r_thigh",
              "skel_l_calf","skel_r_calf","skel_l_foot","skel_r_foot","skel_l_toe0","skel_r_toe0"};
            for(auto name:names){
                int i=slotOf(s,boneIndex(s.obj,name));
                if(i<0){if(a.count==0)break;continue;}
                bool duplicate=false;for(int j=0;j<a.count;++j)if(a.slots[j]==i)duplicate=true;
                if(!duplicate)a.slots[a.count++]=i;
            }
            if(a.count>=12){a.obj=s.obj;a.buf=s.buf;a.n=s.n;util::log("armor pose: bound %d bones",a.count);}
        }
    }
    a.mode=a.obj?mode:0;
    a.pitch=pitch;a.bank=bank;
    bool ready=a.captured&&a.obj!=0;
    g_armorTarget.store(a.mode?a.obj:0,std::memory_order_release);
    ReleaseSRWLockExclusive(&g_armorPoseLock);
    return ready;
#else
    return false;
#endif
}
