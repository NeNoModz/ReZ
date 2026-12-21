// In namespace peds. Original player carrier flight beta; separate from the NPC probe.
namespace carrierflight {
using rez85::flight::Vec;
using rez85::flight::Motion;
using rez85::flight::Input;
static Ped rider{};
static Object prop{};
static Motion motion;
static bool preparing=false,requested=false,air=false,landing=false,unloading=false;
static bool recovered=false,journalFault=false,animOwned=false,dictOwned=false;
static bool moved=false,detachIssued=false,emergency=false;
static bool relaxedPose=true,thrusterFx=false,controller=true,worldFloor=false;
static util::Pad pad{};
static bool padConnected=false;
static rez85::flight::HoldChord chord;
static int animDict=0,animClip=0,fx[2]{};
static bool fxTried=false;
static double fxDeadline=0,nextHold=0;
static int relaxedDict(){return int(util::joaat("ambient@scenarios@stand@wait@male_a@average@base"));}
static int relaxedClip(){return int(util::joaat("base"));}
static bool pollPad(bool enabled,bool focused){
    pad={};padConnected=enabled&&controller&&util::padState(&pad);
    constexpr unsigned both=0x0300; // XInput LB + RB / L1 + R1
    return chord.tick(padConnected&&(pad.buttons&both)==both,enabled&&focused,util::now());
}
static float rootHeight=1,rotationScale=0;
static Vec origin{},lastGoal{};
static double lastTick=0,nextLog=0,landSince=0,missSince=0;
static std::string status="Ready";
static rez85::probe::ScriptedAnimBlock block{};
static constexpr wchar_t journalFile[]=L"rez85-player-flight-state.ini";
static uint64_t donor(){return util::modelKey("ex_dtchdt_m_00");}
static Vec v(Vector3 p){return {p.x,p.y,p.z};}
static Vector3 gv(Vec p){return game::vec(p.x,p.y,p.z);}
static void note(const std::string& s){util::log("REZ85 PLAYER CARRIER: %s",s.c_str());}
static void say(const std::string& s){status=s;note(s);util::notify("REZ85: %s",s.c_str());}
static bool occupied(){return preparing||prop.valid()||rider.valid()||journalFault;}
static bool riderOwned(){return rider.valid()&&rider==game::me()&&game::exists(rider)&&game::modelOf(rider)==donor()&&ENTITY::IS_ENTITY_A_PED(rider);}
static bool propOwned(){return carrierdiag::identity(prop,false)==carrierdiag::Identity::Owned;}
static bool attached(){
    return riderOwned()&&propOwned()&&ENTITY::IS_ENTITY_ATTACHED_TO_ENTITY(rider,prop)&&
           ENTITY::GET_ENTITY_ATTACHED_TO(rider)==prop;
}
static bool journal(){
    util::Ini ini;ini.set("format","1");ini.set("session",util::gameSessionId());
    ini.set("rider",carrierdiag::refText(rider));ini.set("prop",carrierdiag::refText(prop));
    ini.setf("rootHeight",rootHeight);ini.setf("rotationScale",rotationScale);ini.seti("anim",animOwned?1:0);
    ini.seti("dict",animDict);ini.seti("clip",animClip);ini.seti("fx0",fx[0]);ini.seti("fx1",fx[1]);
    bool ok=!util::gameSessionId().empty()&&ini.save(util::dataDir()+journalFile,"# REZ85 player carrier: same process only\n");
    journalFault=!ok;return ok;
}
static bool ready(){
    if(!carrierdiag::nativesReady()||!carrierdiag::animNatives())return false;
    for(uint64_t id:{0x5CE1AA79C886F927ull,0xAEF704E212175383ull,0xF6BAC47309907DF6ull,
        0x37B27ED0E86B4B03ull,0x0121BBE16337CEB2ull,0xBA3B9AE430D463F9ull,
        0x91D0AAF83DCF226Aull,0x3CD34B701F635079ull,0x4F1ED7B7E7660CD7ull,
        0xF206D80B2D261FB3ull,0xF863094301664992ull}){
        if(!game::nativeOk(id)){note(util::fmt("missing native %016llx",(unsigned long long)id));return false;}
    }
    return true;
}
enum class Ray { Unknown, Clear, Hit };
struct RayHit { Vec pos{},normal{}; Entity e{}; };
static Ray ray(Vec a,Vec b,int flags,RayHit* out=nullptr){
    if(!a.finite()||!b.finite())return Ray::Unknown;
    const int handle=SHAPETEST::START_EXPENSIVE_SYNCHRONOUS_SHAPE_TEST_LOS_PROBE(gv(a),gv(b),flags,rider,7);
    if(handle<=0)return Ray::Unknown;
    // Exact output ABI from the existing Spooner / weapons ray implementation.
    alignas(16) uint64_t hit[2]{},end[2]{},normal[2]{},ent[2]{};
    const auto st=vh::invoke<uint32_t>(0xAEF704E212175383ull,handle,hit,end,normal,ent,FALSE);
    if(st!=2)return Ray::Unknown;
    if(!(hit[0]&0xff))return Ray::Clear;
    if(out){
        float p[3]{},n[3]{};std::memcpy(p,end,sizeof p);std::memcpy(n,normal,sizeof n);
        out->pos={p[0],p[1],p[2]};out->normal={n[0],n[1],n[2]};out->e={ent[0],ent[1]};
    }
    return Ray::Hit;
}
static bool ground(Vec p,float& z,int flags=7,float depth=110.f){
    // Probe from below the upper torso so the currently attached, collisionless prop is ignored.
    RayHit h;
    if(ray(p+Vec{0,0,.15f},p-Vec{0,0,depth},flags,&h)!=Ray::Hit||
       !h.pos.finite()||!h.normal.finite()||h.normal.z<.65f||
       (h.e.valid()&&(h.e==prop||ENTITY::IS_ENTITY_A_PED(h.e)||ENTITY::IS_ENTITY_A_VEHICLE(h.e))))return false;
    if(h.pos.z>p.z+.16f||std::abs(h.pos.x-p.x)>.12f||std::abs(h.pos.y-p.y)>.12f)return false;
    z=h.pos.z;return true;
}
static bool floorProbe(Vec p,float& z,bool landingProbe){
    int flags=(!landingProbe&&worldFloor)?1:7;
    return ground(p,z,flags,20.f)||ground(p,z,flags,110.f);
}
static void hold(const char* reason,double now){
    motion.brake();
    if(status!=reason||now>=nextHold){status=reason;note(reason);if(now>=nextHold){util::notify("REZ85: %s",reason);nextHold=now+2;}}
}
static bool clearPath(Vec p,Vec d,bool descending){
    if(d.norm()<.001f)return true;
    Vec dir=d*(1/d.norm());
    // Multiple short rays around the rider, with lookahead. Not a full swept-body collision guarantee.
    Vec lateral{dir.y,-dir.x,0};
    Vec ahead=dir*.5f;
    if(descending)ahead.z=0; // touchdown ray must not predict through the ground
    for(Vec off:{Vec{0,0,.75f},Vec{0,0,.1f}+lateral*.32f,Vec{0,0,.1f}-lateral*.32f,
                 Vec{0,0,-std::max(0.f,rootHeight-.28f)}}){
        if(ray(p+off,p+off+d+ahead,-1)!=Ray::Clear)return false;
    }
    return true;
}
static bool playing(){
    return animOwned&&riderOwned()&&ENTITY::IS_ENTITY_PLAYING_ANIM(rider,animDict,animClip,3);
}
static void stopClip(){
    if(animOwned&&riderOwned())TASK::STOP_ANIM_TASK(rider,animDict,animClip,1.f);
    animOwned=false;
    if(dictOwned){STREAMING::REMOVE_ANIM_DICT(animDict);dictOwned=false;}
}
// Optional native visual emitters; never modify health or start a gameplay fire.
static bool fxReady(){
    for(uint64_t n:{0x6EC70A299A448D0Dull,0x43F2B1700D4DCAC4ull,0x3DCB22ED5EF24F80ull,
        0x5841BD5608DDAE5Full,0x9E1770D5622A500Aull,0xF774ECC4DD68F0C5ull,0x863676D6BA6A670Aull})
        if(!game::nativeOk(n))return false;
    return true;
}
static void stopEffects(){
    if(fxReady())for(int& h:fx)if(h>0){
        if(GRAPHICS::DOES_PARTICLE_FX_LOOPED_EXIST(h)){GRAPHICS::STOP_PARTICLE_FX_LOOPED(h,FALSE);GRAPHICS::REMOVE_PARTICLE_FX(h,FALSE);}
        h=0;
    }
}
static void effects(double now){
    if(!thrusterFx||fxTried||!attached()||!fxReady())return;
    if(!fxDeadline)fxDeadline=now+3;
    if(now>fxDeadline){fxTried=true;note("Optional thruster asset unavailable");return;}
    constexpr uint32_t core=0xC27BFEA1u;
    if(!STREAMING::HAS_NAMED_PTFX_ASSET_LOADED(core)){STREAMING::REQUEST_NAMED_PTFX_ASSET(core);return;}
    fxTried=true;
    for(int j=0;j<2;++j){
        GRAPHICS::USE_PARTICLE_FX_ASSET(int(core));
        fx[j]=vh::invoke<int>(0x5841BD5608DDAE5Full,int(util::joaat("ent_amb_fire_torch")),prop,
            game::vec(j?.16f:-.16f,0,-rootHeight),game::vec(0,0,0),.45f,FALSE,FALSE,FALSE,FALSE,0);
    }
    if(!journal()){stopEffects();landing=emergency=true;}
    note(util::fmt("Optional boot particles %d %d",fx[0],fx[1]));
}
// No normal movement or emergency path writes player coordinates / gravity, or disables player collision.
static bool moveProp(Vec dest,float yaw,float pitch,float bank){
    if(!attached()||!dest.finite()||!std::isfinite(yaw)||!std::isfinite(pitch)||!std::isfinite(bank))return false;
    // Local attachment offset was <= .12m, so bounded pitch/roll does not introduce a big orbit.
    if(rotationScale>0)ENTITY::SET_ENTITY_ROTATION(prop,game::vec(pitch*rotationScale,bank*rotationScale,yaw*rotationScale),2,TRUE);
    else ENTITY::SET_ENTITY_HEADING(prop,yaw);
    ENTITY::SET_ENTITY_COORDS_NO_OFFSET(prop,gv(dest),FALSE,FALSE,FALSE,-1.f);
    return true;
}
static bool cleanup(){
    // Never delete the carrier from under the player, even if the current character/identity changed.
    if(rider.valid()&&game::exists(rider)){
        if(!riderOwned())return false;
        if(ENTITY::IS_ENTITY_ATTACHED(rider)){
            if(!attached())return false;
            float gz{};
            if(!ground(v(game::coords(rider)),gz)||game::coords(rider).z-gz-rootHeight>.22f)return false;
            if(!detachIssued){
                ENTITY::DETACH_ENTITY(rider,FALSE,FALSE);detachIssued=true;return false;
            }
            return false;
        }
    }
    if(propOwned()||(!prop.valid()&&fx[0]==0&&fx[1]==0))stopEffects();
    else if(fx[0]>0||fx[1]>0){fx[0]=fx[1]=0;note("Particle owner not verified; skipped stale handles");}
    stopClip();
    if(prop.valid()){
        const auto id=carrierdiag::identity(prop,false);
        if(id==carrierdiag::Identity::Unknown)return false;
        if(id==carrierdiag::Identity::Owned&&!game::deleteEntity(prop))return false;
    }
    prop={};rider={};air=landing=moved=detachIssued=emergency=false;requested=false;
    lastTick=nextLog=landSince=missSince=fxDeadline=nextHold=0;fxTried=false;worldFloor=false;
    return journal();
}
static void finish(const std::string& why){
    if(cleanup())say(why+" | cleanup verified");
    else {landing=true;emergency=true;if(!detachIssued)say(why+" | recovery pending; do not save/reload");}
}
static bool focus(){
    DWORD pid=0;GetWindowThreadProcessId(GetForegroundWindow(),&pid);
    return pid==GetCurrentProcessId()&&!ui::isOpen()&&!bogdy::engineMenuOpen();
}
static bool key(int k){return ui::keyDown(k);}
static void blockFlightKeys(){
    // The menu already obtains real keyboard state from ViceHook's handler, independently of
    // its GetAsyncKeyState hook. Block only the consumed keys for the next game frame.
    using BlockKey=void(*)(int);
    static const auto blockKey=[](){
        HMODULE h=GetModuleHandleW(L"ViceHook.dll");
        return h?reinterpret_cast<BlockKey>(GetProcAddress(h,"blockGameKey")):nullptr;
    }();
    auto consume=[&](int k){if(blockKey)blockKey(k);else pads::blockKey(k);};
    for(int k:{int('W'),int('A'),int('S'),int('D'),VK_SPACE,VK_CONTROL,VK_SHIFT})consume(k);
    if(key(VK_MENU))consume('7');
}
static const char* context(){
    if(!riderOwned()||!PLAYER::IS_PLAYER_PLAYING(game::player()))return "player changed/not playing";
    if(PLAYER::IS_PLAYER_ONLINE())return "online guard";
    if(ENTITY::IS_ENTITY_DEAD(rider)||PED::IS_PED_IN_ANY_VEHICLE(rider,0,0,0))return "dead/in vehicle";
    if(ENTITY::IS_ENTITY_IN_WATER(rider)||noclip::active()||freecam::active()||teleport::busy()||player::state().freeze)return "movement context changed";
    if(!CAM::IS_SCREEN_FADED_IN()||!CAM::IS_GAMEPLAY_CAM_RENDERING())return "gameplay camera unavailable";
    return nullptr;
}
static void prepare(Ped expected){
    // Worker fiber owns native allocation and initial gate. UI only requests cancellation meanwhile.
    WAIT(250);
    const auto fail=[](const char* why){preparing=false;finish(why);};
    if(!requested||unloading){preparing=false;requested=false;return;}
    rider=expected;rootHeight=1.f;
    if(!ready()||!riderOwned()){rider={};preparing=false;requested=false;say("Required native or Mark85 unavailable");return;}
    auto p=v(game::coords(rider));origin=p;
    float gz{};
    if(context()||ENTITY::IS_ENTITY_ATTACHED(rider)||ENTITY::IS_ENTITY_IN_AIR(rider)||
       ENTITY::GET_ENTITY_SPEED(rider)>.35f||PLAYER::GET_PLAYER_WANTED_LEVEL(rider)>0||
       !ground(p,gz)||p.z-gz<.10f||p.z-gz>1.8f){
        rider={};preparing=false;requested=false;say("Stand still on flat ground in offline free roam");return;
    }
    rootHeight=p.z-gz;
    for(const auto& q:game::nearbyPeds(2.0f,16))if(q!=rider){
        rider={};preparing=false;requested=false;say("Nearby pedestrian; choose an open spot");return;
    }
    for(const auto& q:game::nearbyVehicles(3.f,16))if(game::exists(q)){
        rider={};preparing=false;requested=false;say("Nearby vehicle; choose an open spot");return;
    }
    if(!journal()){rider={};preparing=false;requested=false;say("Cannot record player recovery journal");return;}
    Object op{};
    bool made=game::createObject(carrierdiag::propKey(),gv(p+Vec{0,0,.05f}),&op);
    if(made||(op.valid()&&game::spawnedByKerosene(op)&&carrierdiag::identity(op,false)==carrierdiag::Identity::Owned))prop=op;
    if(!journal()||!made||!propOwned()){fail("Carrier spawn failed");return;}
    ENTITY::SET_ENTITY_AS_MISSION_ENTITY(prop,TRUE,TRUE);
    ENTITY::SET_ENTITY_HAS_GRAVITY(prop,FALSE);
    ENTITY::FREEZE_ENTITY_POSITION(prop,TRUE);
    ENTITY::SET_ENTITY_COLLISION(prop,FALSE,FALSE,FALSE);
    ENTITY::SET_ENTITY_VISIBLE(prop,FALSE);
    if(!requested||unloading||context()||(v(game::coords(rider))-origin).norm()>.35f){fail("Player moved during spawn");return;}
    const float yaw=game::heading(rider);
    if(!std::isfinite(yaw)){fail("Invalid player heading");return;}
    // Verify entity rotation units on the disposable object rather than assuming camera units.
    ENTITY::SET_ENTITY_HEADING(prop,.5f);
    WAIT(0);
    const auto rot=ENTITY::GET_ENTITY_ROTATION(prop,2);
    rotationScale=std::abs(rot.z-.5f)<.10f?1.f:(std::abs(rot.z-28.64789f)<2.f?57.2957795f:0.f);
    note(util::fmt("carrier rotation scale %.3f (0=heading only)",rotationScale));
    ENTITY::SET_ENTITY_HEADING(prop,yaw);
    ENTITY::SET_ENTITY_COORDS_NO_OFFSET(prop,game::coords(rider),FALSE,FALSE,FALSE,-1.f);
    WAIT(0);
    // Native catalog candidate: relaxed wait. Only attach after confirmed playback.
    double deadline=0;
    bool confirmed=false;
    const int options=relaxedPose?2:1;
    for(int attempt=0;attempt<options&&!confirmed;++attempt){
        const bool candidate=relaxedPose&&attempt==0;
        const int dh=candidate?relaxedDict():carrierdiag::dictHash();
        const int ch=candidate?relaxedClip():carrierdiag::clipHash();
        animDict=dh;animClip=ch;
        if(!STREAMING::DOES_ANIM_DICT_EXIST(dh))continue;
        if(!STREAMING::HAS_ANIM_DICT_LOADED(dh)){STREAMING::REQUEST_ANIM_DICT(dh);dictOwned=true;}
        deadline=util::now()+3;
        while(!STREAMING::HAS_ANIM_DICT_LOADED(dh)&&util::now()<deadline){
            if(!requested||unloading||context()){fail("Animation load cancelled");return;}WAIT(0);
        }
        if(!STREAMING::HAS_ANIM_DICT_LOADED(dh)){stopClip();continue;}
        const Vec before=v(game::coords(rider))-origin;
        if(!requested||unloading||context()||std::hypot(before.x,before.y)>.35f||std::abs(before.z)>.85f||ENTITY::IS_ENTITY_ATTACHED(rider)){
            fail("Takeoff context changed");return;
        }
        animOwned=true;
        if(!journal()){animOwned=false;fail("Cannot journal animation ownership");return;}
        block=rez85::probe::makeScriptedAnim(uint32_t(dh),uint32_t(ch),true);
        TASK::CLEAR_PED_TASKS(rider,TRUE,FALSE);
        TASK::PLAY_ENTITY_SCRIPTED_ANIM(rider,reinterpret_cast<Any>(block.bytes.data()));
        deadline=util::now()+3;double clipSince=-1;
        while(util::now()<deadline){
            const Vec drift=v(game::coords(rider))-origin;
            if(!requested||unloading||context()||std::hypot(drift.x,drift.y)>.35f||std::abs(drift.z)>.85f){fail("Ground animation interrupted");return;}
            if(playing()){if(clipSince<0)clipSince=util::now();if(util::now()-clipSince>=.25)break;}
            else clipSince=-1;
            WAIT(0);
        }
        confirmed=clipSince>=0&&util::now()-clipSince>=.25&&playing();
        const Vec test=v(game::coords(rider));float surface{};
        confirmed=confirmed&&ground(test,surface)&&test.z-surface>=.10f&&test.z-surface<=1.8f;
        if(confirmed){note(candidate?"Relaxed pose playback confirmed":"Proven stretch playback confirmed");break;}
        stopClip();if(!journal()){fail("Could not journal clip cleanup");return;}WAIT(0);
    }
    if(!confirmed){fail("Player did not confirm native animation");return;}
    // The validated NPC clip changes the observed root height (~.43m in the user's log).
    // Recalibrate after clip playback, rather than mistaking root motion for a failed attachment.
    const Vec settled=v(game::coords(rider));
    if(!ground(settled,gz)||settled.z-gz<.10f||settled.z-gz>1.8f){fail("Animated ground height unavailable");return;}
    rootHeight=settled.z-gz;
    float mapZ{};worldFloor=ground(settled,mapZ,1,20.f)&&std::abs(mapZ-gz)<.25f;
    note(util::fmt("REZ85 PLAYER CARRIER BETA world-floor=%d",int(worldFloor)));
    if(!journal()){fail("Cannot record calibrated height");return;}
    ENTITY::SET_ENTITY_COORDS_NO_OFFSET(prop,gv(settled),FALSE,FALSE,FALSE,-1.f);
    WAIT(0);
    if(!requested||unloading||context()||!playing()){fail("Alignment interrupted");return;}
    // Exact NPC-proven attachment flags, with near-zero local offset.
    const auto offset=ENTITY::GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS(prop,game::coords(rider));
    if(!v(offset).finite()||v(offset).norm()>.12f){fail("Carrier alignment failed");return;}
    const Vec base=v(game::coords(rider)),baseProp=v(game::coords(prop));
    if(!clearPath(base,{0,0,.5f},false)){fail("Takeoff space obstructed");return;}
    ENTITY::ATTACH_ENTITY_TO_ENTITY(rider,prop,0,offset,game::vec(0,0,0),FALSE,FALSE,FALSE,FALSE,2);
    deadline=util::now()+1;
    while(!attached()&&util::now()<deadline){if(!requested||unloading||context())break;WAIT(0);}
    if(!attached()||!requested||unloading){fail("Player attachment was not confirmed");return;}
    // Same .5m lift and sustained .4s verification as the NPC trial, this time on the local player.
    if(!moveProp(baseProp+Vec{0,0,.5f},yaw,0,0)){fail("Lift command rejected");return;}
    deadline=util::now()+1.6;double hold=-1;
    while(util::now()<deadline){
        if(!requested||unloading||context()||!attached()||!playing()||PED::IS_PED_FALLING(rider)||PED::IS_PED_RAGDOLL(rider)){fail("Player lift gate interrupted");return;}
        const auto dp=v(game::coords(rider))-base,dc=v(game::coords(prop))-baseProp;
        if(dp.norm()>.8f||dc.norm()>.8f){fail("Unexpected carrier displacement");return;}
        if((dc-Vec{0,0,.5f}).norm()<.12f&&(dp-dc).norm()<.12f){
            if(hold<0)hold=util::now();if(util::now()-hold>=.40)break;
        }else hold=-1;
        WAIT(0);
    }
    if(hold<0||util::now()-hold<.40){fail("Player did not follow and hold");return;}
    motion.start(yaw);origin=base;lastGoal=v(game::coords(rider));
    preparing=false;air=true;landing=false;emergency=false;lastTick=util::now();nextLog=lastTick;
    say("Player lift + native clip verified. Alt+7 or LB+RB: land");
}
static void start(Ped p){
    if(!recovered||unloading||occupied()||carrierdiag::occupied()||jobs::busy()){util::notify("Flight or cleanup busy");return;}
    preparing=requested=true;status="Preparing player flight";ui::close();
    if(!jobs::post("REZ85 player flight takeoff",[p]{prepare(p);})){preparing=requested=false;say("Takeoff queue rejected");}
}
static void requestLand(){
    if(preparing){requested=false;return;}
    if(occupied()&&!landing){landing=true;landSince=0;motion.brake();status="Landing";}
}
static void toggleLanding(){
    if(landing&&!emergency&&!unloading&&!detachIssued){landing=false;landSince=0;motion.brake();status="Flying";return;}
    requestLand();
}
static void recover(){
    if(recovered||!game::exists(game::me()))return;
    recovered=true;auto path=util::dataDir()+journalFile;
    if(!util::fileExists(path))return;
    util::Ini ini;
    if(!ini.load(path)||util::gameSessionId().empty()){journalFault=true;say("Recovery journal unavailable; restart game");return;}
    if(ini.get("session")!=util::gameSessionId()){journal();return;}
    if(ini.get("format")!="1"||!carrierdiag::parseRef(ini.get("rider"),rider)||
       !carrierdiag::parseRef(ini.get("prop"),prop)){
        rider={};prop={};journalFault=true;say("Invalid recovery journal; restart game");return;
    }
    if(!rider.valid()&&!prop.valid())return;
    rootHeight=ini.getf("rootHeight",-1);
    if(!ready()||!(rootHeight>=.1f&&rootHeight<=1.8f)){journalFault=true;say("Recovery identity/height unavailable; restart game");return;}
    animOwned=ini.geti("anim",0)==1;landing=emergency=true;
    animDict=ini.geti("dict",carrierdiag::dictHash());animClip=ini.geti("clip",carrierdiag::clipHash());
    if(!((animDict==carrierdiag::dictHash()&&animClip==carrierdiag::clipHash())||
         (animDict==relaxedDict()&&animClip==relaxedClip()))){animOwned=false;note("Unrecognized clip in journal");}
    if(propOwned()&&riderOwned()){
        fx[0]=ini.geti("fx0",0);fx[1]=ini.geti("fx1",0);stopEffects();journal();
    }
    if(riderOwned()){origin=v(game::coords(rider));motion.start(game::heading(rider));}
    rotationScale=ini.getf("rotationScale",0);
    if(rotationScale!=1.f&&std::abs(rotationScale-57.2957795f)>.01f)rotationScale=0;
    lastTick=util::now();
    say("Same-session carrier recovery; landing");
}
static void tick(){
    if((preparing||(!journalFault&&prop.valid()&&rider.valid()&&attached()))&&focus()){
        blockFlightKeys();if(padConnected)pads::keepCameraPad(false);
    }
    if(preparing||!occupied()||journalFault)return;
    if(!riderOwned()){
        // If the original ref no longer exists then no player remains attached to this carrier.
        if(!rider.valid()||!game::exists(rider)){finish("Player reference gone");}
        else if(status!="Player changed; restart game"){say("Player changed; restart game");}
        return;
    }
    if(!attached()){
        if(ENTITY::IS_ENTITY_ATTACHED(rider)){if(status!="Unexpected parent; restart game")say("Unexpected parent; restart game");return;}
        finish(detachIssued?"Landed":"Attachment released");return;
    }
    if(PLAYER::IS_PLAYER_ONLINE()||!PLAYER::IS_PLAYER_PLAYING(game::player())||!CAM::IS_SCREEN_FADED_IN()){
        if(status!="Context unavailable; restart if necessary")say("Context unavailable; restart if necessary");
        return;
    }
    const double now=util::now();
    float dt=lastTick?float(now-lastTick):1.f/60;lastTick=now;
    if(dt<=0||!std::isfinite(dt))return;
    Vec p=v(game::coords(rider)),c=v(game::coords(prop));
    if(!p.finite()||!c.finite())return;
    if(moved&&(p-lastGoal).norm()>.45f){
        if(missSince==0)missSince=now;
        if(now-missSince>.20&&!emergency){say("Carrier tracking lost; recovering");landing=emergency=true;motion.brake();}
        // Wait for the native movement to settle; do not integrate further commands.
        if(!emergency)return;
    }else missSince=0;
    // Native actions are disabled for this frame only. Mouse/camera, menu and emergency controls stay available.
    // The engine's documented name hashes cover sprint/jump/duck; axis names are best-effort.
    for(const char* action:{"INPUT_MOVE_LR","INPUT_MOVE_UD","INPUT_MOVE","INPUT_SPRINT","INPUT_JUMP","INPUT_DUCK","INPUT_ENTER"})
        PAD::DISABLE_CONTROL_ACTION(0,util::joaat(action),TRUE);
    if(!landing){
        const char* why=context();
        if(why||!playing()||PED::IS_PED_FALLING(rider)||PED::IS_PED_RAGDOLL(rider)){
            landing=emergency=true;motion.brake();say(std::string("Recovering: ")+(why?why:"clip/falling/ragdoll gate"));
        }
    }
    float gz{};
    const bool known=floorProbe(p,gz,landing||emergency||unloading);
    if(!known&&(landing||emergency||unloading)){hold("Landing surface not verified; holding",now);return;}
    if(emergency||unloading){
        // A known surface directly below, bounded descent. No unsafe detach at altitude.
        float dz=p.z-gz-rootHeight;
        if(dz<=.15f){finish("Recovery landing");return;}
        const Vec d{0,0,-std::min(dz-.07f,std::min(dt,.05f)*2.f)};
        if(clearPath(p,d,true)&&moveProp(c+d,game::heading(rider),0,0)){lastGoal=p+d;moved=true;}
        return;
    }
    Input i{};i.position=p;i.origin=origin;i.dt=dt;i.ground=gz;i.groundKnown=known;i.rootHeight=rootHeight;
    const auto r=CAM::GET_GAMEPLAY_CAM_ROT(2);
    i.yaw=r.z*(game::rotIsDegrees()?.01745329252f:1.f);
    i.focus=focus();i.land=landing;
    if(!i.focus&&!landing)motion.brake();
    if(i.focus){i.forward=float(key('W')-key('S'));i.strafe=float(key('D')-key('A'));
        i.vertical=float(key(VK_SPACE)-key(VK_CONTROL));i.boost=key(VK_SHIFT);
        if(padConnected){
            auto analog=rez85::flight::stick(float(pad.lx)/32767.f,float(pad.ly)/32767.f);
            i.forward=rez85::flight::clamp(i.forward+analog.y,-1,1);i.strafe=rez85::flight::clamp(i.strafe+analog.x,-1,1);
            i.vertical=rez85::flight::clamp(i.vertical+float((pad.buttons&0x1000)!=0)-float((pad.buttons&0x2000)!=0),-1,1);
            i.boost=i.boost||(pad.buttons&0x0040);i.brake=(pad.buttons&0x4000)!=0; // L3, X/Square
        }
    }
    auto s=motion.tick(i);
    if(!s.valid){motion.brake();return;}
    if(s.touchdown){
        if(!landSince)landSince=now;
        if(now-landSince>.18){finish("Landed");return;}
    }else landSince=0;
    // Unknown ground no longer blocks ascent/level flight. Descent and landing still require a fresh verified surface.
    auto safe=[&](Vec d){
        if(d.norm()<=.001f)return true;
        float g2{};
        const bool destKnown=floorProbe(p+d,g2,landing||d.z<0);
        if(d.z<0&&!destKnown)return false;
        if(destKnown&&p.z+d.z-g2-rootHeight<(landing?.02f:.30f))return false;
        return clearPath(p,d,d.z<0);
    };
    if(!safe(s.delta)){
        // When a passing vehicle or nearby wall blocks diagonal ascent, try only the requested vertical component.
        const Vec up{0,0,s.delta.z};
        if(!landing&&up.z>0&&i.vertical>0&&safe(up)){motion.brake();s.delta=up;s.pitch=s.bank=0;}
        else {hold("Obstacle / terrain blocked; holding",now);return;}
    }
    if(status!="Flying"&&!landing)status="Flying";
    else if(landing)status="Landing";
    if(!moveProp(c+s.delta,s.yaw,s.pitch,s.bank)){landing=emergency=true;return;}
    moved=true;lastGoal=p+s.delta;
    if(now>=nextLog){
        nextLog=now+.5;note(util::fmt("air=%d land=%d h=%.2f clip=%d fall=%d pose=%.2f,%.2f step=%.3f",
            int(air),int(landing),known?p.z-gz-rootHeight:-1.f,int(playing()),int(PED::IS_PED_FALLING(rider)),s.pitch,s.bank,s.delta.norm()));
    }
    if(!landing)effects(now);
    // Existing native light primitive: original temporary repulsor/boot effects, no third-party animation assets.
    auto light=[&](float x,float y,float z,float radius,float strength){
        auto q=ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS(rider,game::vec(x,y,z));
        vh::invoke<void>(0xF206D80B2D261FB3ull,q,105,210,255,radius,strength);
    };
    const float power=landing?2.f:(i.boost?8.f:5.f);
    light(0,.23f,.4f,.55f,3.f);light(-.16f,0,-rootHeight,.95f,power);light(.16f,0,-rootHeight,.95f,power);
    light(0,0,-rootHeight-.45f,1.2f,power*.65f);
    light(-.38f,0,-.2f,.4f,2.f);light(.38f,0,-.2f,.4f,2.f);
}
static void unload(){unloading=true;requestLand();if(!preparing&&occupied()){emergency=true;tick();}}
} // namespace carrierflight

