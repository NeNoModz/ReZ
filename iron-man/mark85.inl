// Included in peds.cpp inside namespace peds. REZ85 controller v2.
#include "carrier_native.inl"
#include "player_flight_native.inl"
namespace armor {
static mk46::Controller suit;
static mk46::Output state;
static rezflight::Controller flight;
static rezflight::Output motion;
static bool launch=false,enabled=false,active=false,usePose=true,poseReady=false;
static bool useCarrier=true;
static Ped bound{};
static float sampleTime=0,idleTime=0,speechTime=0;
static Vector3 lastPosition{},prevVelocity{};
static float airTime=0,ix=0,iy=0,iz=0;
static bool haveVelocity=false;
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
    airTime=ix=iy=iz=0;haveVelocity=false;
    flight=rezflight::Controller{};motion={};
}
static void reset(){release();enabled=launch=false;state={};suit=mk46::Controller{};bound=Ped{};}
static void takeoff(const Ped& me,Vector3 p,float yaw,float height){
    lastPosition=p;flight.start({p.x,p.y,p.z},yaw,height);
    active=true;sampleTime=speechTime=0;airTime=ix=iy=iz=0;haveVelocity=false;
    TASK::CLEAR_PED_TASKS_IMMEDIATELY(me,FALSE,FALSE);
    PED::SET_PED_CAN_RAGDOLL(me,FALSE);
    PED::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT(me,FALSE);
    PED::SET_RAGDOLL_BLOCKING_FLAGS(me,ragdollFlags);
    // Enter the game's airborne locomotion state before commanding flight.
    // A grounded ped ignores direct velocity (confirmed by user log).
    TASK::TASK_JUMP(me,TRUE);
    AUDIO::STOP_CURRENT_PLAYING_AMBIENT_SPEECH(me,0);
    AUDIO::STOP_CURRENT_PLAYING_SPEECH(me,0);
    AUDIO::STOP_PED_SPEAKING(me,TRUE);
    AUDIO::DISABLE_PED_PAIN_AUDIO(me,TRUE);
    util::log("REZ85 v2.1: task jump / force flight start pose=%d height=%.3f",int(poseReady),height);
    util::notify(poseReady?"Flight v2.1 takeoff":"Flight v2 takeoff (pose unavailable; see log)");
}
static void tick(){
    static bool held=false;
    bool down=carrierflight::key('7');
    bool edge=down&&!held;held=down;
    carrierflight::recover();
    DWORD flightPid=0;GetWindowThreadProcessId(GetForegroundWindow(),&flightPid);
    const bool flightInput=flightPid==GetCurrentProcessId()&&!ui::isOpen()&&!bogdy::engineMenuOpen();
    carrierflight::pollPad((enabled&&useCarrier)||carrierflight::occupied(),flightInput);
    if(carrierflight::occupied()){
        if(rez85::flight::toggleRequested(launch,edge,flightInput))carrierflight::toggleLanding();
        launch=false;carrierflight::tick();return;
    }
    if(!enabled)return;
    const auto me=game::me();
    if(!game::exists(me)||me!=bound||game::modelOf(me)!=donor()||
       ENTITY::IS_ENTITY_DEAD(me)||PED::IS_PED_IN_ANY_VEHICLE(me,0,0,0)||noclip::active()||
       player::state().freeze||teleport::busy()){reset();return;}
    float dt=vh::invoke<float>(0xEB31C3C7A18DFDD6ULL);
    if(!(dt>0&&dt<1))return;
    const bool input=flightInput;
    auto key=[&](int k){return input&&(GetAsyncKeyState(k)&0x8000)!=0;};
    const bool change=rez85::flight::toggleRequested(launch,edge,flightInput);launch=false;
    if(useCarrier&&change){
        bodyshape::armorPoseSet(Ped{},0,0,0,0,0);poseReady=false;
        carrierflight::start(me);return;
    }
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
        if(!useCarrier&&usePose&&grounded&&ENTITY::GET_ENTITY_SPEED(me)<.15f){
            idleTime+=std::min(dt,.05f);
            if(idleTime>.4f)poseReady=bodyshape::armorPoseSet(me,1,0,0,0,0);
        }else{idleTime=0;bodyshape::armorPoseSet(Ped{},3,0,0,0,0);}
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
        PED::SET_PED_CAN_RAGDOLL(me,FALSE);
        PED::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT(me,FALSE);
        PED::SET_RAGDOLL_BLOCKING_FLAGS(me,ragdollFlags);
        ENTITY::SET_ENTITY_HEADING(me,motion.yaw); // entity heading is radians, independent of camera units
        // Reuse the known Super Jump force primitive. Do not cancel TASK_JUMP or disable gravity
        // while it is transitioning. After liftoff, use measured world-space velocity feedback.
        bool airborne=ENTITY::IS_ENTITY_IN_AIR(me)||PED::IS_PED_FALLING(me);
        auto actual=vh::invoke<Vector3>(0x95BE623A0D24F67EULL,me,FALSE);
        if(airborne&&std::isfinite(actual.x)&&std::isfinite(actual.y)&&std::isfinite(actual.z)){
            const float step=std::min(dt,.05f);
            airTime+=step;
            if(airTime<=.12f&&motion.phase==rezflight::Phase::Launch){
                ENTITY::SET_ENTITY_VELOCITY(me,game::vec(v.x,v.y,std::max(actual.z,v.z)));
            }else{
                auto m=actual;
                if(haveVelocity){m.x=(m.x+prevVelocity.x)*.5f;m.y=(m.y+prevVelocity.y)*.5f;m.z=(m.z+prevVelocity.z)*.5f;}
                auto limit=[](float x){return std::clamp(x,-20.f,20.f);};
                float ex=v.x-m.x,ey=v.y-m.y,ez=v.z-m.z;
                ix=limit(ix+ex*step);iy=limit(iy+ey*step);iz=limit(iz+ez*step);
                float fx=limit(.8f*ex+4.f*ix),fy=limit(.8f*ey+4.f*iy),fz=limit(.8f*ez+2.f*iz);
                ENTITY::APPLY_FORCE_TO_ENTITY(me,1,game::vec(fx,fy,fz),game::vec(0,0,0),0,FALSE,TRUE,TRUE,FALSE,TRUE);
            }
            prevVelocity=actual;haveVelocity=true;
        }else{haveVelocity=false;ix=iy=iz=0;}
        if(usePose)poseReady=bodyshape::armorPoseSet(me,2,motion.pitch,motion.bank,motion.poseBlend,motion.clock);
        speechTime+=dt;sampleTime+=dt;
        if(speechTime>.4f){
            AUDIO::STOP_PED_SPEAKING(me,TRUE);AUDIO::DISABLE_PED_PAIN_AUDIO(me,TRUE);
            if(AUDIO::IS_AMBIENT_SPEECH_PLAYING(me))AUDIO::STOP_CURRENT_PLAYING_AMBIENT_SPEECH(me,0);
            speechTime=0;
        }
        if(sampleTime>=.5f){
            util::log("REZ85 v2: phase=%d h=%.2f req=%.2f,%.2f,%.2f observed=%.2f,%.2f,%.2f pose=%d pitch=%.2f air=%d jumping=%d raw=%.2f,%.2f,%.2f",
              int(motion.phase),altitude,v.x,v.y,v.z,(p.x-lastPosition.x)/sampleTime,(p.y-lastPosition.y)/sampleTime,(p.z-lastPosition.z)/sampleTime,int(poseReady),motion.pitch,int(airborne),int(PED::IS_PED_JUMPING(me)),actual.x,actual.y,actual.z);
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
static bool carrierRestoreBlocked(){
    if(!carrierflight::occupied())return false;
    carrierflight::requestLand();util::notify("Land first; then restore your character");return true;
}
void armorStop(){carrierflight::unload();carrierdiag::unload();if(armor::enabled&&!carrierflight::occupied())armor::reset();}
int buildMark85(){
    int id=ui::create("Iron Man | Mark 85","rez85");
    ui::get(id).action("Equip Mark 85","Free roam only. Requires the suit replacement. Wait on flat ground.",[]{
        if(carrierdiag::occupied()||carrierflight::occupied())return util::notify("Finish carrier flight/probe or cleanup first");
        if(armor::enabled)return util::notify("Land and restore your character first");
        jobs::post("Equipping Mark 85",[]{
            if(game::modelOf(game::me())!=armor::donor()&&(!game::modelIsPed(armor::donor())||!game::setPlayerModel(armor::donor())))
                return util::notify("Donor unavailable. Check ViceHook.log");
            armor::bound=game::me();armor::enabled=true;becameNote("Mark 85");
        });
    }).action("Take off / Land","Player carrier beta 4. Top-row 7 or select this action with Cross/Enter; WASD, Space/E up, Ctrl/Q down, Shift/R boost, X brake. Offline open free roam only.",[]{
        if(armor::enabled){armor::launch=true;ui::close();}else util::notify("Equip Mark 85 first");
    }).val([]{return carrierflight::status;})
    .action("Flight controller","Player carrier beta 4 (default) or REZ85 Flight v2 force-flight fallback. Change only on the ground.",[]{
        if(armor::active||carrierflight::occupied())return util::notify("Land first");
        armor::useCarrier=!armor::useCarrier;
    }).val([]{return armor::useCarrier?std::string("Player carrier"):std::string("Legacy force");})
    .action("Carrier pose","Neutral feet-together arms-down stance (trial), relaxed, or proven stretch. Candidate must pass the takeoff gate. Change on ground.",[]{
        if(armor::active||carrierflight::occupied())return util::notify("Land first");
        carrierflight::poseChoice=(carrierflight::poseChoice+1)%3;
    }).val([]{return std::string(carrierflight::poseChoice==0?"Neutral arms":carrierflight::poseChoice==1?"Relaxed":"Proven stretch");})
    .action("Controller flight","Use Take off / Land in the REZ menu (Cross) or top-row 7. Left stick steer, right stick camera, Cross/R2 ascend, Circle/L2 descend, L3 boost, Square brake. No native focus shortcut. Change on ground.",[]{
        if(armor::active||carrierflight::occupied())return util::notify("Land first");
        carrierflight::controller=!carrierflight::controller;
    }).val([]{return carrierflight::controller?std::string("On"):std::string("Off");})
    .action("Repulsor effects","Boot and palm world particles plus a visual glow fallback. No gameplay fire. Trial; change on ground.",[]{
        if(armor::active||carrierflight::occupied())return util::notify("Land first");
        carrierflight::thrusterFx=!carrierflight::thrusterFx;
    }).val([]{return carrierflight::thrusterFx?std::string("On (trial)"):std::string("Off");})
    .action("Carrier limb animation","Adaptive measured joints (trial), Beta 3 additive pose, or native clip only. Change on ground.",[]{
        if(armor::active||carrierflight::occupied())return util::notify("Land first");
        if(carrierflight::limbPose&&carrierflight::adaptivePose)carrierflight::adaptivePose=false;
        else if(carrierflight::limbPose)carrierflight::limbPose=false;
        else{carrierflight::limbPose=true;carrierflight::adaptivePose=true;}
    }).val([]{return std::string(!carrierflight::limbPose?"Native only":carrierflight::adaptivePose?"Adaptive (trial)":"Beta 3");})
    .action("Repulsor style","Directional bone-tracked exhaust and thrust-dependent lighting, or original Beta 3. Change on ground.",[]{
        if(armor::active||carrierflight::occupied())return util::notify("Land first");
        carrierflight::directionalFx=!carrierflight::directionalFx;
    }).val([]{return std::string(carrierflight::directionalFx?"Directional (trial)":"Beta 3");})
    .action("Flight camera","Experimental follow camera with speed-dependent FOV. Off uses the verified gameplay camera; no noclip fallback. Change on ground.",[]{
        if(armor::active||carrierflight::occupied())return util::notify("Land first");
        carrierflight::cinematicCamera=!carrierflight::cinematicCamera;
    }).val([]{return std::string(carrierflight::cinematicCamera?"Chase (trial)":"Gameplay");})
    .action("Flight pose test","Legacy force-flight procedural hover/cruise pose. Toggle only on ground.",[]{
        if(armor::active||carrierflight::occupied())return util::notify("Land first");
        armor::usePose=!armor::usePose;bodyshape::armorPoseSet(Ped{},0,0,0,0,0);armor::poseReady=false;
        util::notify("Flight pose %s",armor::usePose?"on":"off");
    }).val([]{return armor::usePose?std::string("On"):std::string("Off");})
    .action("Run carrier probe (NPC only)","Offline free roam, no missions; stand still in a wide empty flat area. No suit needed. This moves a disposable NPC, not your player.",[]{
        if(armor::enabled||carrierflight::occupied())return util::notify("Restore character before the probe");
        carrierdiag::start();
    }).val([]{return carrierdiag::status;})
    .action("Run native animation probe","Same helper lift, with a known standing clip loaded through the game's native animation system. Stay still in offline free roam.",[]{
        if(armor::enabled||carrierflight::occupied())return util::notify("Restore character before the probe");
        carrierdiag::start(true);
    })
    .action("Cancel / clean carrier probe","Cancel the NPC trial or retry cleanup. Do not reload plugins while it runs.",[]{carrierdiag::cancelOrClean();})
    .action("Reactor status","Alt+1 pulses, Alt+3 charges (visual only).",[]{
        util::notify("Reactor %.0f%% | Heat %.0f%%",armor::state.reactor,armor::state.heat);
    }).action("Restore character","Land first. Restore before missions, saving or phone use.",[]{
        if(carrierRestoreBlocked())return;
        if(armor::active){armor::launch=true;return util::notify("Landing. Select Restore again on the ground");}
        armor::reset();restoreOriginal();
    });
    return id;
}



