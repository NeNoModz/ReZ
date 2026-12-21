// Included in peds.cpp inside namespace peds. REZ85 controller v2.
namespace armor {
static mk46::Controller suit;
static mk46::Output state;
static rezflight::Controller flight;
static rezflight::Output motion;
static bool launch=false,enabled=false,active=false,usePose=true,poseReady=false;
static Ped bound{};
static float sampleTime=0,idleTime=0,speechTime=0;
static Vector3 lastPosition{};
static constexpr int ragdollFlags=0x3FFFF & ~(1<<12);
static uint64_t donor(){return util::modelKey("ex_dtchdt_m_00");}
static void release(){
    bodyshape::armorPoseSet(Ped{},0,0,0,0,0);
    if(active&&game::exists(bound)){
        PED::SET_PED_GRAVITY(bound,TRUE);
        ENTITY::SET_ENTITY_HAS_GRAVITY(bound,TRUE);
        AUDIO::DISABLE_PED_PAIN_AUDIO(bound,FALSE);
        AUDIO::STOP_PED_SPEAKING(bound,FALSE);
        if(bound!=game::me()||!player::state().noRagdoll){
            PED::SET_PED_CAN_RAGDOLL(bound,TRUE);
            PED::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT(bound,TRUE);
            PED::CLEAR_RAGDOLL_BLOCKING_FLAGS(bound,Hash(ragdollFlags));
        }
        if(!ENTITY::IS_ENTITY_DEAD(bound)&&!PED::IS_PED_IN_ANY_VEHICLE(bound,0,0,0)){
            ENTITY::SET_ENTITY_VELOCITY(bound,game::vec(0,0,0));
            TASK::CLEAR_PED_TASKS_IMMEDIATELY(bound,FALSE,FALSE);
        }
    }
    active=poseReady=false;sampleTime=speechTime=idleTime=0;
    flight=rezflight::Controller{};motion={};
}
static void reset(){release();enabled=launch=false;state={};suit=mk46::Controller{};bound=Ped{};}
static void takeoff(const Ped& me,Vector3 p,float yaw,float height){
    lastPosition=p;flight.start({p.x,p.y,p.z},yaw,height);
    active=true;sampleTime=speechTime=0;
    TASK::CLEAR_PED_TASKS_IMMEDIATELY(me,FALSE,FALSE);
    PED::SET_PED_CAN_RAGDOLL(me,FALSE);
    PED::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT(me,FALSE);
    PED::SET_RAGDOLL_BLOCKING_FLAGS(me,ragdollFlags);
    // Distinct from the old freeze/teleport path: leave collision and physics active.
    ENTITY::SET_ENTITY_HAS_GRAVITY(me,FALSE);
    PED::SET_PED_GRAVITY(me,FALSE);
    AUDIO::STOP_CURRENT_PLAYING_AMBIENT_SPEECH(me,0);
    AUDIO::STOP_CURRENT_PLAYING_SPEECH(me,0);
    AUDIO::STOP_PED_SPEAKING(me,TRUE);
    AUDIO::DISABLE_PED_PAIN_AUDIO(me,TRUE);
    util::log("REZ85 v2: gravity flight start pose=%d height=%.3f",int(poseReady),height);
    util::notify(poseReady?"Flight v2 takeoff":"Flight v2 takeoff (pose unavailable; see log)");
}
static void tick(){
    static bool held=false;
    bool down=(GetAsyncKeyState(VK_MENU)&0x8000)&&(GetAsyncKeyState('7')&0x8000);
    bool edge=down&&!held;held=down;
    if(!enabled)return;
    const auto me=game::me();
    if(!game::exists(me)||me!=bound||game::modelOf(me)!=donor()||
       ENTITY::IS_ENTITY_DEAD(me)||PED::IS_PED_IN_ANY_VEHICLE(me,0,0,0)||noclip::active()||
       player::state().freeze||teleport::busy()){reset();return;}
    float dt=vh::invoke<float>(0xEB31C3C7A18DFDD6ULL);
    if(!(dt>0&&dt<1))return;
    DWORD pid=0;GetWindowThreadProcessId(GetForegroundWindow(),&pid);
    const bool input=pid==GetCurrentProcessId()&&!ui::isOpen();
    auto key=[&](int k){return input&&(GetAsyncKeyState(k)&0x8000)!=0;};
    const bool change=launch||(input&&edge);launch=false;
    Vector3 p=game::coords(me), r=CAM::GET_GAMEPLAY_CAM_ROT(2);
    float scale=game::rotIsDegrees()?.01745329252f:1.f;
    float yaw=r.z*scale,pitch=r.x*scale;
    float altitude=ENTITY::GET_ENTITY_HEIGHT_ABOVE_GROUND(me,TRUE);
    bool groundKnown=std::isfinite(altitude)&&altitude>=0;
    bool grounded=groundKnown&&!ENTITY::IS_ENTITY_IN_AIR(me);
    if(!std::isfinite(yaw)||!std::isfinite(pitch)){if(active)release();return;}
    mk46::Input in{};in.dt=dt;in.rigReady=in.assetReady=true;
    in.grounded=grounded;in.suitUp=state.mode==mk46::Mode::Off;
    in.repulsor=key(VK_MENU)&&key('1');in.unibeam=key(VK_MENU)&&key('3');
    state=suit.tick(in);
    if(!active){
        if(usePose&&grounded&&ENTITY::GET_ENTITY_SPEED(me)<.15f){
            idleTime+=std::min(dt,.05f);
            if(idleTime>.4f)poseReady=bodyshape::armorPoseSet(me,1,0,0,0,0);
        }else{idleTime=0;poseReady=false;bodyshape::armorPoseSet(Ped{},0,0,0,0,0);}
        if(change){
            if(state.mode!=mk46::Mode::Grounded||!grounded||!std::isfinite(p.z)||altitude>2.f)
                util::notify("Wait on stable ground before takeoff");
            else takeoff(me,p,yaw,altitude);
        }
    }
    auto light=[](Vector3 q,float radius,float strength){vh::invoke<void>(0xF206D80B2D261FB3ULL,q,105,210,255,radius,strength);};
    auto pos=[&](float x,float y,float z){return ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS(me,game::vec(x,y,z));};
    auto chest=pos(0,.23f,.4f);
    light(chest,.55f,state.deployment*(1+state.charge*4));
    if(active){
        rezflight::Input fi{};fi.dt=dt;fi.position={p.x,p.y,p.z};fi.yaw=yaw;fi.pitch=pitch;
        fi.altitude=altitude;fi.groundKnown=groundKnown;fi.grounded=grounded;
        fi.forward=float(key('W')-key('S'));fi.strafe=float(key('D')-key('A'));
        fi.vertical=float(key(VK_SPACE)-key(VK_CONTROL));fi.boost=key(VK_SHIFT);
        fi.land=change&&motion.phase!=rezflight::Phase::Idle;
        auto prior=motion.phase;motion=flight.tick(fi);
        if(motion.phase==rezflight::Phase::Failed||motion.phase==rezflight::Phase::Finished){
            bool failed=motion.phase==rezflight::Phase::Failed;
            util::log("REZ85 v2: %s height=%.3f",failed?"lift failed":"landed",altitude);
            release();util::notify(failed?"Flight v2 blocked; see ViceHook.log":"Flight v2 landed");return;
        }
        auto v=motion.velocity;
        // Never silently switch back to noclip. Engine collision remains on.
        ENTITY::SET_ENTITY_HAS_GRAVITY(me,FALSE);
        PED::SET_PED_GRAVITY(me,FALSE);
        PED::SET_PED_CAN_RAGDOLL(me,FALSE);
        PED::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT(me,FALSE);
        PED::SET_RAGDOLL_BLOCKING_FLAGS(me,ragdollFlags);
        ENTITY::SET_ENTITY_HEADING(me,motion.yaw); // entity heading is radians, independent of camera units
        ENTITY::SET_ENTITY_VELOCITY(me,game::vec(v.x,v.y,v.z));
        if(usePose)poseReady=bodyshape::armorPoseSet(me,2,motion.pitch,motion.bank,motion.poseBlend,motion.clock);
        speechTime+=dt;sampleTime+=dt;
        if(speechTime>.4f){
            AUDIO::STOP_PED_SPEAKING(me,TRUE);AUDIO::DISABLE_PED_PAIN_AUDIO(me,TRUE);
            if(AUDIO::IS_AMBIENT_SPEECH_PLAYING(me))AUDIO::STOP_CURRENT_PLAYING_AMBIENT_SPEECH(me,0);
            speechTime=0;
        }
        if(sampleTime>=.5f){
            util::log("REZ85 v2: phase=%d h=%.2f req=%.2f,%.2f,%.2f observed=%.2f,%.2f,%.2f pose=%d pitch=%.2f",
              int(motion.phase),altitude,v.x,v.y,v.z,(p.x-lastPosition.x)/sampleTime,(p.y-lastPosition.y)/sampleTime,(p.z-lastPosition.z)/sampleTime,int(poseReady),motion.pitch);
            lastPosition=p;sampleTime=0;
        }
        if(prior==rezflight::Phase::Launch&&motion.phase==rezflight::Phase::Hover)util::notify("Flight v2 lift verified");
        // Temporary thruster lights; actual particles are a later visual milestone.
        float strength=1+4*motion.thrust;
        light(pos(-.16f,0,-.9f),.8f,strength);light(pos(.16f,0,-.9f),.8f,strength);
        light(pos(-.38f,0,-.2f),.4f,strength*.6f);light(pos(.38f,0,-.2f),.4f,strength*.6f);
    }
    if(state.handPulse||state.chestPulse){
        auto q=state.chestPulse?chest:pos(.38f,.45f,.2f);
        for(int k=0;k<(state.chestPulse?16:5);++k){light(q,1.4f,6.f);q.x-=sinf(yaw);q.y+=cosf(yaw);q.z+=sinf(pitch);}
    }
}
}
void armorStop(){if(armor::enabled)armor::reset();}
int buildMark85(){
    int id=ui::create("Iron Man | Mark 85","rez85");
    ui::get(id).action("Equip Mark 85","Free roam only. Requires the suit replacement. Wait on flat ground.",[]{
        if(armor::enabled)return util::notify("Land and restore your character first");
        jobs::post("Equipping Mark 85",[]{
            if(game::modelOf(game::me())!=armor::donor()&&(!game::modelIsPed(armor::donor())||!game::setPlayerModel(armor::donor())))
                return util::notify("Donor unavailable. Check ViceHook.log");
            armor::bound=game::me();armor::enabled=true;becameNote("Mark 85");
        });
    }).action("Take off / Land","REZ85 Flight v2 (experimental gravity flight). Alt+7 toggles, WASD, Space/Ctrl, Shift boosts.",[]{
        if(armor::enabled){armor::launch=true;ui::close();}else util::notify("Equip Mark 85 first");
    }).action("Flight pose test","Original procedural hover/cruise pose. Toggle only on ground.",[]{
        if(armor::active)return util::notify("Land first");
        armor::usePose=!armor::usePose;bodyshape::armorPoseSet(Ped{},0,0,0,0,0);armor::poseReady=false;
        util::notify("Flight pose %s",armor::usePose?"on":"off");
    }).val([]{return armor::usePose?std::string("On"):std::string("Off");})
    .action("Reactor status","Alt+1 pulses, Alt+3 charges (visual only).",[]{
        util::notify("Reactor %.0f%% | Heat %.0f%%",armor::state.reactor,armor::state.heat);
    }).action("Restore character","Land first. Restore before missions, saving or phone use.",[]{
        if(armor::active){armor::launch=true;return util::notify("Landing. Select Restore again on the ground");}
        armor::reset();restoreOriginal();
    });
    return id;
}
