// Included in peds.cpp inside namespace peds, after the standard restore helper.
namespace armor {
static mk46::Controller suit;
static mk46::Output state;
static bool launch=false, enabled=false;
static Ped bound{};
static flight_assist::Lift lift;
static bool protectedFlight=false, poseCaptured=false, usePose=false;
static float flightYaw=0, lean=0, bank=0, recovery=0, speech=0;
static float launchZ=0, launchTime=0, sampleTime=0, previousZ=0;
static bool confirmed=false;
static Vector3 flightPos{};
static float groundOffset=1.f;
static constexpr int ragdollFlags=0x3FFFF & ~(1<<12);
static void release(){
    bodyshape::armorPoseSet(Ped{},0,0,0);
    poseCaptured=false;
    if(protectedFlight&&game::exists(bound)){
        ENTITY::SET_ENTITY_COLLISION(bound,TRUE,TRUE,FALSE);
        if(bound!=game::me()||!player::state().freeze) ENTITY::FREEZE_ENTITY_POSITION(bound,FALSE);
        ENTITY::SET_ENTITY_VELOCITY(bound,game::vec(0,0,0));
        AUDIO::DISABLE_PED_PAIN_AUDIO(bound,FALSE);
        AUDIO::STOP_PED_SPEAKING(bound,FALSE);
        if(bound!=game::me()||!player::state().noRagdoll){
            PED::SET_PED_CAN_RAGDOLL(bound,TRUE);
            PED::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT(bound,TRUE);
            PED::CLEAR_RAGDOLL_BLOCKING_FLAGS(bound,Hash(ragdollFlags));
        }
        if(!ENTITY::IS_ENTITY_DEAD(bound)&&!PED::IS_PED_IN_ANY_VEHICLE(bound,0,0,0)){
            TASK::CLEAR_PED_TASKS_IMMEDIATELY(bound,FALSE,FALSE);
            if(!ENTITY::IS_ENTITY_IN_AIR(bound))ENTITY::SET_ENTITY_VELOCITY(bound,game::vec(0,0,0));
        }
    }
    protectedFlight=false; confirmed=false; launchTime=sampleTime=0; lean=bank=recovery=speech=0;
}
static void startProtection(const Ped& me,float yaw){
    flightYaw=yaw;lean=bank=recovery=speech=0;
    flightPos=game::coords(me);
    groundOffset=std::max(.5f,ENTITY::GET_ENTITY_HEIGHT_ABOVE_GROUND(me,TRUE));
    launchZ=previousZ=flightPos.z; launchTime=sampleTime=0; confirmed=false;
    protectedFlight=true;
    ENTITY::FREEZE_ENTITY_POSITION(me,TRUE);
    ENTITY::SET_ENTITY_COLLISION(me,FALSE,FALSE,FALSE);
    PED::SET_PED_CAN_RAGDOLL(me,FALSE);
    PED::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT(me,FALSE);
    PED::SET_RAGDOLL_BLOCKING_FLAGS(me,ragdollFlags);
    TASK::CLEAR_PED_TASKS_IMMEDIATELY(me,FALSE,FALSE);
    AUDIO::STOP_CURRENT_PLAYING_AMBIENT_SPEECH(me,0);
    AUDIO::STOP_CURRENT_PLAYING_SPEECH(me,0);
    AUDIO::STOP_PED_SPEAKING(me,TRUE);
    AUDIO::DISABLE_PED_PAIN_AUDIO(me,TRUE);
    util::log("armor flight: protection engaged; standing pose %s",poseCaptured?"captured":"unavailable");
}
static uint64_t donor(){return util::modelKey("ex_dtchdt_m_00");}
static void reset(){
    release(); enabled=launch=false; lift.reset(); state={}; suit=mk46::Controller{}; bound=Ped{};
}
static void tick(){
    static bool held=false;
    bool down=(GetAsyncKeyState(VK_NUMPAD7)&0x8000)!=0 || ((GetAsyncKeyState(VK_MENU)&0x8000)!=0 && (GetAsyncKeyState('7')&0x8000)!=0);
    bool edge=down&&!held; held=down;
    if(!enabled)return;
    const auto me=game::me();
    if(!game::exists(me)||me!=bound||game::modelOf(me)!=donor()||
       ENTITY::IS_ENTITY_DEAD(me)||PED::IS_PED_IN_ANY_VEHICLE(me,0,0,0)||noclip::active()||player::state().freeze||teleport::busy()){
        reset();return;
    }
    float dt=vh::invoke<float>(0xEB31C3C7A18DFDD6ULL);
    if(!(dt>0&&dt<1))return;
    DWORD pid=0; GetWindowThreadProcessId(GetForegroundWindow(),&pid);
    bool input=pid==GetCurrentProcessId()&&!ui::isOpen();
    auto key=[&](int k){return input&&(GetAsyncKeyState(k)&0x8000)!=0;};
    mk46::Input in{};
    in.dt=dt;in.rigReady=in.assetReady=true;
    in.altitude=ENTITY::GET_ENTITY_HEIGHT_ABOVE_GROUND(me,TRUE);
    in.groundKnown=std::isfinite(in.altitude)&&in.altitude>=0;
    lift.tick(dt,in.altitude);
    in.grounded=in.groundKnown&&lift.ground(ENTITY::IS_ENTITY_IN_AIR(me)!=0,in.altitude,state.applyFlight,
        state.mode==mk46::Mode::Landing,key(VK_CONTROL));
    if(protectedFlight) in.grounded=state.mode==mk46::Mode::Landing && in.groundKnown && in.altitude<=groundOffset+.15f;
    in.suitUp=state.mode==mk46::Mode::Off;
    bool change=launch||(input&&edge);launch=false;
    in.takeoff=change&&state.mode==mk46::Mode::Grounded;
    in.land=change&&state.applyFlight;
    Vector3 r=CAM::GET_GAMEPLAY_CAM_ROT(2);
    float scale=game::rotIsDegrees()?.017453293f:1.f;
    float yaw=r.z*scale,pitch=r.x*scale;
    mk46::Vec f{-sinf(yaw)*cosf(pitch),cosf(yaw)*cosf(pitch),sinf(pitch)};
    if(!f.finite())return;
    in.move=f*float(key('W')-key('S'))+mk46::Vec{cosf(yaw),sinf(yaw),0}*float(key('D')-key('A'))+mk46::Vec{0,0,float(key(VK_SPACE)-(key(VK_CONTROL)))};
    in.boost=key(VK_SHIFT);in.repulsor=key(VK_NUMPAD1);in.unibeam=key(VK_NUMPAD3);
    if(usePose&&!state.applyFlight&&in.grounded&&ENTITY::GET_ENTITY_SPEED(me)<.35f&&!in.takeoff)
        poseCaptured=bodyshape::armorPoseSet(me,1,0,0);
    state=suit.tick(in);
    if(in.takeoff&&state.applyFlight){lift.start();startProtection(me,yaw);util::notify("Takeoff requested");}
    if(state.restoreFlight){release();lift.reset();util::notify("Flight ended");}
    auto light=[](Vector3 p,float radius,float strength){
        vh::invoke<void>(0xF206D80B2D261FB3ULL,p,105,210,255,radius,strength);
    };
    auto pos=[&](float x,float y,float z){return ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS(me,game::vec(x,y,z));};
    auto chest=pos(0,.23f,.4f);
    light(chest,.55f,state.deployment*(1+state.charge*4));
    if(state.applyFlight){
        auto v=state.velocity;
        PED::SET_PED_CAN_RAGDOLL(me,FALSE);
        PED::SET_PED_CAN_RAGDOLL_FROM_PLAYER_IMPACT(me,FALSE);
        PED::SET_RAGDOLL_BLOCKING_FLAGS(me,ragdollFlags);
        recovery+=dt;speech+=dt;
        if(recovery>.5f&&PED::IS_PED_RAGDOLL(me)){
            TASK::CLEAR_PED_TASKS_IMMEDIATELY(me,FALSE,FALSE);
            recovery=0;
        }
        if(speech>.5f){
            AUDIO::STOP_PED_SPEAKING(me,TRUE);
            AUDIO::DISABLE_PED_PAIN_AUDIO(me,TRUE);
            if(AUDIO::IS_AMBIENT_SPEECH_PLAYING(me))AUDIO::STOP_CURRENT_PLAYING_AMBIENT_SPEECH(me,0);
            speech=0;
        }
        float speed=std::hypot(v.x,v.y);
        float goal=speed>1.f?std::atan2(-v.x,v.y):yaw;
        float diff=std::remainder(goal-flightYaw,6.283185307f);
        float blend=1-std::exp(-dt*6.f);
        flightYaw=std::remainder(flightYaw+diff*blend,6.283185307f);
        float tilt=state.mode==mk46::Mode::Landing?0.f:-std::clamp(speed/45.f,0.f,1.f)*1.05f;
        lean+=(tilt-lean)*blend;
        bank+=(std::clamp(-diff*.3f,-.35f,.35f)-bank)*blend;
        ENTITY::SET_ENTITY_HEADING(me,flightYaw);
        if(usePose)bodyshape::armorPoseSet(me,2,lean,bank);
        float z=game::coords(me).z;
        const bool landing=state.mode==mk46::Mode::Landing;
        if(!std::isfinite(z)){reset();return;}
        launchTime+=std::min(dt,.1f); sampleTime+=std::min(dt,.1f);
        if(!confirmed&&!landing&&z-launchZ>=3.f){
            confirmed=true; lift.remaining=0; lift.holding=false;
            util::notify("Flight engaged: lift verified");
        }
        float vz=v.z;
        if(landing){v.x=v.y=0; vz=-2.f;}
        if(!confirmed&&!landing){
            // Keep requesting lift until measured displacement confirms takeoff.
            vz=std::clamp((launchZ+3.5f-flightPos.z)*4.f,1.f,6.f);
            v.x=v.y=0;
            if(launchTime>4.f){
                util::log("armor flight: takeoff failed, dz=%.3f height=%.3f",z-launchZ,in.altitude);
                release();lift.reset();suit=mk46::Controller{};state={};
                util::notify("Takeoff blocked; see log");return;
            }
        }
        if(sampleTime>=.25f){
            util::log("armor flight: z=%.3f dz=%.3f height=%.3f requestedVz=%.3f observedVz=%.3f",z,z-launchZ,in.altitude,vz,(z-previousZ)/sampleTime);
            previousZ=z;sampleTime=0;
        }
        // Use the pinned upstream noclip movement primitive, not ped velocity.
        const float step=std::min(dt,.05f);
        if(!in.groundKnown){v.x=v.y=0;vz=std::max(0.f,vz);}
        if(in.groundKnown && vz<0) vz=std::max(vz,(groundOffset-in.altitude)/step);
        flightPos.x+=std::clamp(v.x,-20.f,20.f)*step;
        flightPos.y+=std::clamp(v.y,-20.f,20.f)*step;
        flightPos.z+=std::clamp(vz,-6.f,8.f)*step;
        ENTITY::FREEZE_ENTITY_POSITION(me,TRUE);
        ENTITY::SET_ENTITY_COLLISION(me,FALSE,FALSE,FALSE);
        game::teleport(me,flightPos);
        light(pos(0,0,-1),1.4f,3.f);
    }
    if(state.handPulse||state.chestPulse){
        auto p=state.chestPulse?chest:pos(.38f,.45f,.2f);
        for(int i=0;i<(state.chestPulse?16:5);++i){
            light(p,1.4f,6.f);p.x+=f.x;p.y+=f.y;p.z+=f.z;
        }
    }
}
}
void armorStop(){if(armor::enabled)armor::reset();}
int buildMark85(){
    int id=ui::create("Iron Man | Mark 85","rez85");
    ui::get(id).action("Equip Mark 85","Free roam only. Requires the ReZ suit replacement. Wait two seconds on flat ground.",[]{
        if(armor::enabled)return util::notify("Land and restore your character first");
        jobs::post("Equipping Mark 85",[]{
            if(game::modelOf(game::me())!=armor::donor()&&(!game::modelIsPed(armor::donor())||!game::setPlayerModel(armor::donor())))
                return util::notify("Donor unavailable. Check ViceHook.log");
            armor::bound=game::me();armor::enabled=true;
            becameNote("Mark 85");
        });
    }).action("Take off / Land","Experimental position flight: open outdoor areas only; wall collision disabled. Alt+7 toggles flight. WASD moves, Space rises, Ctrl descends.",[]{
        if(armor::enabled){armor::launch=true;ui::close();}else util::notify("Equip Mark 85 first");
    }).action("Flight pose test","Experimental procedural standing / cruise pose. Toggle only on the ground.",[]{
        if(armor::state.applyFlight)return util::notify("Land first");
        armor::usePose=!armor::usePose;
        bodyshape::armorPoseSet(Ped{},0,0,0);
        armor::poseCaptured=false;
        util::notify("Flight pose %s",armor::usePose?"on":"off");
    }).val([]{return armor::usePose?std::string("On"):std::string("Off");})
    .action("Reactor status","Num 1 pulses and Num 3 charges a light burst. Visual effects only.",[]{
        util::notify("Reactor %.0f%% | Heat %.0f%%",armor::state.reactor,armor::state.heat);
    }).action("Restore character","Land first. Restore before missions, saving or phone use.",[]{
        if(armor::state.applyFlight){armor::launch=true;return util::notify("Landing. Select Restore again on the ground");}
        armor::reset(); restoreOriginal();
    });
    return id;
}
