// Included in peds.cpp inside namespace peds, after the standard restore helper.
namespace armor {
static mk46::Controller suit;
static mk46::Output state;
static bool launch=false, enabled=false;
static Ped bound{};
static flight_assist::Lift lift;
static uint64_t donor(){return util::modelKey("ex_dtchdt_m_00");}
static void reset(){
    enabled=launch=false; lift.reset(); state={}; suit=mk46::Controller{}; bound=Ped{};
}
static void tick(){
    static bool held=false;
    bool down=(GetAsyncKeyState(VK_CONTROL)&0x8000)&&(GetAsyncKeyState(VK_SHIFT)&0x8000)&&(GetAsyncKeyState('I')&0x8000);
    bool edge=down&&!held; held=down;
    if(!enabled)return;
    const auto me=game::me();
    if(!game::exists(me)||me!=bound||game::modelOf(me)!=donor()||
       ENTITY::IS_ENTITY_DEAD(me)||PED::IS_PED_IN_ANY_VEHICLE(me,0,0,0)){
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
        state.mode==mk46::Mode::Landing,key(VK_CONTROL)&&!down);
    in.suitUp=state.mode==mk46::Mode::Off;
    bool change=launch||(input&&edge);launch=false;
    in.takeoff=change&&state.mode==mk46::Mode::Grounded;
    in.land=change&&state.applyFlight;
    Vector3 r=CAM::GET_GAMEPLAY_CAM_ROT(2);
    float scale=game::rotIsDegrees()?.017453293f:1.f;
    float yaw=r.z*scale,pitch=r.x*scale;
    mk46::Vec f{-sinf(yaw)*cosf(pitch),cosf(yaw)*cosf(pitch),sinf(pitch)};
    if(!f.finite())return;
    in.move=f*float(key('W')-key('S'))+mk46::Vec{cosf(yaw),sinf(yaw),0}*float(key('D')-key('A'))+mk46::Vec{0,0,float(key(VK_SPACE)-(key(VK_CONTROL)&&!down))};
    in.boost=key(VK_SHIFT);in.repulsor=key('J');in.unibeam=key('K');
    state=suit.tick(in);
    if(in.takeoff&&state.applyFlight){lift.start();util::notify("Flight engaged");}
    if(state.restoreFlight){lift.reset();util::notify("Flight ended");}
    auto light=[](Vector3 p,float radius,float strength){
        vh::invoke<void>(0xF206D80B2D261FB3ULL,p,105,210,255,radius,strength);
    };
    auto pos=[&](float x,float y,float z){return ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS(me,game::vec(x,y,z));};
    auto chest=pos(0,.23f,.4f);
    light(chest,.55f,state.deployment*(1+state.charge*4));
    if(state.applyFlight){
        auto v=state.velocity;
        float z=game::coords(me).z;
        float vz=lift.vertical(v.z,z,dt,state.mode==mk46::Mode::Landing,std::fabs(in.move.z)>.01f||std::fabs(v.z)>.5f);
        ENTITY::SET_ENTITY_VELOCITY(me,game::vec(v.x,v.y,vz));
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
    }).action("Take off / Land","Ctrl+Shift+I toggles flight. WASD moves, Space rises, Ctrl descends and Shift boosts.",[]{
        if(armor::enabled){armor::launch=true;ui::close();}else util::notify("Equip Mark 85 first");
    }).action("Reactor status","J pulses and K charges a light burst. Visual effects only.",[]{
        util::notify("Reactor %.0f%% | Heat %.0f%%",armor::state.reactor,armor::state.heat);
    }).action("Restore character","Land first. Restore before missions, saving or phone use.",[]{
        if(armor::state.applyFlight){armor::launch=true;return util::notify("Landing. Select Restore again on the ground");}
        armor::reset(); restoreOriginal();
    });
    return id;
}
