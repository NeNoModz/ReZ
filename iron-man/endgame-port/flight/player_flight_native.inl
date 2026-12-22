// In namespace peds. Original player carrier flight beta 4; separate from the NPC probe.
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
static int poseChoice=0; // neutral / relaxed / proven stretch
static bool thrusterFx=true,controller=true,worldFloor=false;
static bool limbPose=true,limbReady=false,adaptivePose=true;
static bool cinematicCamera=false, directionalFx=true;
static int chaseCam=-1;
static bool chaseVerified=false,chaseTried=false,chaseHaveGp=false,chaseLastPlayerValid=false;
static rez85::flight::CameraGrace cameraGrace;
static Vec chaseEye{},chaseLastGp{},chaseLastPlayer{};
static float chaseYaw=0,chasePitch=0,chaseFov=60,presentationSpeed=0;
static double chaseVerifyAt=0;

static double poseStarted=0;
static float effectPower=.5f;
static util::Pad pad{};
static bool padConnected=false;
static unsigned padRoute=0;
static double nextInputLog=0;
static bool key(int k);
static int animDict=0,animClip=0,fx[4]{};
static int fxAttempts[4]{},boneIndexCache[8]{-2,-2,-2,-2,-2,-2,-2,-2};
static bool fxTried=false;
static double fxDeadline=0,nextHold=0;
static int neutralDict(){return int(util::joaat("ambient@scenarios@shared@stand@feettogether@armsneutral@male_a@average@base"));}
static int relaxedDict(){return int(util::joaat("ambient@scenarios@stand@wait@male_a@average@base"));}
static int relaxedClip(){return int(util::joaat("base"));}
static void pollPad(bool enabled,bool focused){
    pad={};padConnected=false;padRoute=0;
    if(enabled&&controller&&focused){
        const bool direct=util::padState(&pad);
        if(direct)padRoute|=1;
        // Raw layer GameInput, not the state filtered for the game. Prefer real USB/HID/SDL input.
        uint32_t raw[7]{};
        const bool keyboard=key('W')||key('A')||key('S')||key('D')||key('Q')||key('E')||key(VK_SPACE)||key(VK_CONTROL)||key(VK_SHIFT);
        if(!keyboard&&pads::readFlightLayerPad(raw)){
            float axes[6]{};std::memcpy(axes,raw+1,sizeof axes);
            auto q=rez85::flight::gameInputFrame(raw[0],axes);
            const auto ax=[](float v){return SHORT(std::lround(v*32767));};
            auto merge=[&](SHORT& x,SHORT& y,float nx,float ny){
                if(std::abs(nx)+std::abs(ny)>(std::abs(int(x))+std::abs(int(y)))/32767.f){x=ax(nx);y=ax(ny);}
            };
            // If the layer has a keyboard-emulated pad, its idle reading cannot erase a real HID reading.
            pad.buttons|=WORD(q.buttons);merge(pad.lx,pad.ly,q.lx,q.ly);merge(pad.rx,pad.ry,q.rx,q.ry);
            pad.leftTrigger=std::max(pad.leftTrigger,BYTE(std::lround(q.lt*255)));
            pad.rightTrigger=std::max(pad.rightTrigger,BYTE(std::lround(q.rt*255)));
            padRoute|=2;
        }
        // ViceHook also delivers controller button events to the menu keyboard handler.
        const std::pair<int,WORD> buttons[]={{VK_GAMEPAD_A,0x1000},{VK_GAMEPAD_B,0x2000},{VK_GAMEPAD_X,0x4000},
            {VK_GAMEPAD_Y,0x8000},{VK_GAMEPAD_LEFT_SHOULDER,0x100},{VK_GAMEPAD_RIGHT_SHOULDER,0x200},
            {VK_GAMEPAD_LEFT_THUMBSTICK_BUTTON,0x40},{VK_GAMEPAD_RIGHT_THUMBSTICK_BUTTON,0x80}};
        // Use virtual events only if neither direct route supplies the pad. Prevent stale virtual buttons.
        if(!padRoute){
            for(const auto& b:buttons)if(ui::keyDown(b.first)){pad.buttons|=b.second;padRoute|=4;}
            if(ui::keyDown(VK_GAMEPAD_LEFT_TRIGGER)){pad.leftTrigger=255;padRoute|=4;}
            if(ui::keyDown(VK_GAMEPAD_RIGHT_TRIGGER)){pad.rightTrigger=255;padRoute|=4;}
        }
        padConnected=padRoute!=0;
    }
    const double now=util::now();
    if(enabled&&focused&&now>=nextInputLog){
        nextInputLog=now+.65;
        util::log("REZ85 INPUT: route=%u pad=%04x LX=%d LY=%d LT=%u RT=%u keys7=%d up=%d down=%d boost=%d",
            padRoute,unsigned(pad.buttons),int(pad.lx),int(pad.ly),unsigned(pad.leftTrigger),unsigned(pad.rightTrigger),
            int(key('7')),int(key(VK_SPACE)||key('E')),int(key(VK_CONTROL)||key('Q')),int(key(VK_SHIFT)||key('R')));
    }
    // Raw pad data controls movement only. Do not intercept native focus/weapon-wheel
    // chords or turn them into flight requests; use the existing guarded REZ menu.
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
    ini.seti("dict",animDict);ini.seti("clip",animClip);ini.seti("chaseCam",chaseCam);
    for(int j=0;j<4;++j)ini.seti(util::fmt("fx%d",j),fx[j]);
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
static Ray ray(Vec a,Vec b,int flags,RayHit* out=nullptr,bool ignoreProp=false){
    if(!a.finite()||!b.finite())return Ray::Unknown;
    const int handle=SHAPETEST::START_EXPENSIVE_SYNCHRONOUS_SHAPE_TEST_LOS_PROBE(gv(a),gv(b),flags,ignoreProp?Entity(prop):Entity(rider),7);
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
// Optional chase camera. The default remains the known gameplay camera. Never fall
// back to the freecam's no-clip mode. Camera ownership is paired with the carrier journal.
static bool chaseNatives(){
    for(uint64_t id:{0x15B993B9A8320786ull,0x89B028FBEAC52BA8ull,0x2802AEBAB1981F49ull,
        0x9EC7FF3778D6A435ull,0x1B6BD1B0CCD7EE98ull,0x3AC92C60BBEA0759ull,
        0x611B6219061182BEull,0xF52878E69C20597Eull,0x77262BD6D89991A6ull,
        0x13D4BE90ACAD1FDAull,0xE7EF47199C103381ull})
        if(!game::nativeOk(id))return false;
    return true;
}
static bool chaseOwned(){return chaseCam>=0&&chaseNatives()&&CAM::DOES_CAM_EXIST(chaseCam);}
static bool chaseRendering(){return chaseOwned()&&CAM::IS_CAM_RENDERING(chaseCam);}
static void stopChase(bool recovery=false){
    if(chaseOwned()){
        // Never disable another script camera. During a failed initial activation only
        // undo our own active request; recovery uses a stricter actually-rendering check.
        if(chaseRendering()||(!recovery&&!chaseVerified&&CAM::IS_CAM_ACTIVE(chaseCam)&&!CAM::IS_GAMEPLAY_CAM_RENDERING()))
            CAM::RENDER_SCRIPT_CAMS(FALSE,FALSE,0,TRUE,FALSE,0);
        CAM::SET_CAM_ACTIVE(chaseCam,FALSE);
        CAM::DESTROY_CAM(chaseCam,FALSE);
    }
    chaseCam=-1;chaseVerified=false;chaseHaveGp=false;
}
static bool safeCamera(Vec look,Vec& eye){
    RayHit h{};
    auto r=ray(look,eye,7,&h);
    if(r==Ray::Hit&&h.e==prop)r=ray(look,eye,7,&h,true);
    if(r==Ray::Unknown)return false;
    if(r==Ray::Hit)eye=rez85::flight::clipCamera(look,eye,h.pos);
    return eye.finite()&&(eye-look).norm()>.85f;
}
static void updateChase(Vec p,float speed,float dt,double now,bool focused){
    using namespace rez85::flight;
    if(!cinematicCamera||!air||landing||emergency||unloading){if(chaseCam>=0){stopChase();journal();}return;}
    if(chaseCam<0){
        if(chaseTried||!focused||!CAM::IS_GAMEPLAY_CAM_RENDERING())return;
        chaseTried=true;
        if(!chaseNatives()){note("BETA4 chase camera natives missing; gameplay camera retained");return;}
        auto r=CAM::GET_GAMEPLAY_CAM_ROT(2);const float scale=game::rotIsDegrees()?.01745329252f:1.f;
        chaseYaw=r.z*scale;chasePitch=clamp(r.x*scale,-.6f,.45f);
        if(!std::isfinite(chaseYaw)||!std::isfinite(chasePitch))return;
        auto t=followTarget(p,chaseYaw,chasePitch,speed);if(!safeCamera(t.look,t.eye))return;
        chaseCam=CAM::CREATE_CAMERA(util::joaat("DEFAULT_SCRIPTED_CAMERA"),FALSE);
        if(chaseCam<0||!chaseOwned()){chaseCam=-1;note("BETA4 chase camera unavailable; gameplay camera retained");return;}
        // Journal only our handle before requesting a camera render.
        if(!journal()){stopChase();return;}
        chaseEye=t.eye;chaseLastPlayer=p;chaseLastPlayerValid=true;chaseFov=t.fov;chaseVerifyAt=now+.45;
        CAM::SET_CAM_COORD(chaseCam,gv(t.eye),FALSE);
        CAM::SET_CAM_ROT(chaseCam,game::vec(t.pitch/scale,0,t.yaw/scale),2,FALSE);
        CAM::SET_CAM_FOV(chaseCam,chaseFov);
        CAM::SET_CAM_ACTIVE(chaseCam,TRUE);
        CAM::RENDER_SCRIPT_CAMS(TRUE,FALSE,0,TRUE,FALSE,0);
        note(util::fmt("BETA4 chase camera candidate handle=%d",chaseCam));
        return;
    }
    if(!chaseOwned()){chaseCam=-1;chaseVerified=false;journal();return;}
    if(!chaseVerified&&now>=chaseVerifyAt){
        const Vec actual=v(CAM::GET_FINAL_RENDERED_CAM_COORD());
        if(chaseRendering()&&actual.finite()&&(actual-chaseEye).norm()<1.1f){
            chaseVerified=true;note("BETA4 chase camera verified");
        }else{note("BETA4 chase camera rejected; gameplay camera retained");stopChase();journal();return;}
    }else if(chaseVerified&&!chaseRendering()){
        note("BETA4 chase camera interrupted; released");stopChase();journal();return;
    }
    // Preserve mouse look (sample the game's underlying camera deltas) and use real
    // right-stick values if present. Never add both routes for the same stick motion.
    const float scale=game::rotIsDegrees()?.01745329252f:1.f;
    const auto g=CAM::GET_GAMEPLAY_CAM_ROT(2);const Vec gp{g.x*scale,0,g.z*scale};
    auto look=padConnected?stick(float(pad.rx)/32767.f,float(pad.ry)/32767.f):Vec{};
    if(focused&&chaseVerified){
        if(look.norm()>.005f){
            chaseYaw-=look.x*2.25f*std::min(dt,.05f);
            chasePitch+=look.y*1.35f*std::min(dt,.05f);
        }else if(gp.finite()&&chaseHaveGp){
            chaseYaw+=clamp(std::remainder(gp.z-chaseLastGp.z,6.2831853f),-.20f,.20f);
            chasePitch+=clamp(gp.x-chaseLastGp.x,-.12f,.12f);
        }
        chaseYaw=std::remainder(chaseYaw,6.2831853f);chasePitch=clamp(chasePitch,-.6f,.45f);
    }
    chaseLastGp=gp;chaseHaveGp=gp.finite();
    auto t=followTarget(p,chaseYaw,chasePitch,speed);
    // Smooth only the offset from the player rather than lagging the camera behind at
    // high speed. Re-check the smoothed position itself; snap inward at walls.
    Vec translated=chaseEye+(p-chaseLastPlayer);
    if(!chaseLastPlayerValid)translated=chaseEye;
    Vec eye=translated+(t.eye-translated)*smoothAlpha(7,dt);
    if(!safeCamera(t.look,eye)){
        note("BETA4 chase camera obstructed; gameplay camera retained");stopChase();journal();return;
    }
    chaseEye=eye;chaseLastPlayer=p;chaseLastPlayerValid=true;
    chaseFov+=(t.fov-chaseFov)*smoothAlpha(3.8f,dt);
    const Vec d=t.look-eye;
    CAM::SET_CAM_COORD(chaseCam,gv(eye),FALSE);
    CAM::SET_CAM_ROT(chaseCam,game::vec(std::atan2(d.z,std::hypot(d.x,d.y))/scale,0,std::atan2(-d.x,d.y)/scale),2,FALSE);
    CAM::SET_CAM_FOV(chaseCam,chaseFov);
}

static bool ground(Vec p,float& z,int flags=7,float depth=160.f){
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
    return ground(p,z,flags,20.f)||ground(p,z,flags,160.f);
}
static void hold(const char* reason,double now){
    motion.brake();
    status=reason;if(now>=nextHold){note(reason);util::notify("REZ85: %s",reason);nextHold=now+2;}
}
static RayHit lastObstacle{};
static const char* pathWhy="Path clear";
static bool clearPath(Vec p,Vec d,bool descending){
    lastObstacle={};pathWhy="Path clear";
    if(d.norm()<.001f)return true;
    Vec dir=d*(1/d.norm());
    // Multiple short rays around the rider, with lookahead. Not a full swept-body collision guarantee.
    Vec lateral{dir.y,-dir.x,0};
    Vec ahead=dir*.25f;
    if(descending)ahead.z=0; // touchdown ray must not predict through the ground
    for(Vec off:{Vec{0,0,.75f},Vec{0,0,.1f}+lateral*.32f,Vec{0,0,.1f}-lateral*.32f,
                 Vec{0,0,-std::max(0.f,rootHeight-.38f)}}){
        RayHit h{};
        const Vec a=p+off,b=a+d+ahead;
        Ray r=ray(a,b,-1,&h);
        // The invisible carrier can be returned by shape tests. Retry with that exact entity excluded.
        if(r==Ray::Hit&&h.e==prop){h={};r=ray(a,b,-1,&h,true);}
        if(r!=Ray::Clear){lastObstacle=h;pathWhy=r==Ray::Unknown?"Collision query unavailable":"Collision ray hit";return false;}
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
        0x98DF1D7AC33CD18Cull,0x36B017C42C5B56A0ull,0x9E1770D5622A500Aull,
        0xF774ECC4DD68F0C5ull,0x863676D6BA6A670Aull})
        if(!game::nativeOk(n))return false;
    return true;
}
static void stopEffects(){
    if(game::nativeOk(0x9E1770D5622A500Aull)&&game::nativeOk(0xF774ECC4DD68F0C5ull)&&game::nativeOk(0x863676D6BA6A670Aull)){
        for(int& h:fx)if(h>0){
            if(GRAPHICS::DOES_PARTICLE_FX_LOOPED_EXIST(h)){GRAPHICS::STOP_PARTICLE_FX_LOOPED(h,FALSE);GRAPHICS::REMOVE_PARTICLE_FX(h,FALSE);}
            h=0;
        }
    }
}
static bool hasEffects(){for(int h:fx)if(h>0)return true;return false;}
struct Nozzle{Vec at{},axis{};};
static Nozzle nozzlePoint(int j){
    const Vec center=v(game::coords(rider));
    // Measured ankle/hand and calf/forearm positions give a point slightly beyond each joint.
    // If the metaped has no checked bone, fall back to its local visual offset.
    const char* names[]={"SKEL_L_Foot","SKEL_R_Foot","SKEL_L_Hand","SKEL_R_Hand",
        "SKEL_L_Calf","SKEL_R_Calf","SKEL_L_Forearm","SKEL_R_Forearm"};
    auto bone=[&](int k,Vec& pos){
        auto& idx=boneIndexCache[k];
        if(idx==-2){
            idx=-1;
            if(game::nativeOk(0x3893EDB145357016ull)&&game::nativeOk(0xCB97E35A7D305AF1ull))
                idx=ENTITY::GET_ENTITY_BONE_INDEX_BY_NAME(rider,int(util::joaat(names[k])));
            note(util::fmt("REZ85 nozzle %s bone=%d",names[k],idx));
        }
        if(idx<0||idx>=4096)return false;
        pos=v(ENTITY::GET_WORLD_POSITION_OF_ENTITY_BONE(rider,idx));
        return pos.finite()&&(pos-center).norm()<2.f&&(pos-center).norm()>.05f;
    };
    Vec tip{},parent{};
    if(bone(j,tip)&&bone(j+4,parent)){
        const Vec d=tip-parent;const float n=d.norm();
        if(n>.05f&&n<.85f){const Vec axis=d*(1/n);return {tip+axis*(j<2?.075f:.055f),axis};}
    }
    const Vec at=bone(j,tip)?tip:v(ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS(rider,game::vec(j%2?(j<2?.16f:.38f):(j<2?-.16f:-.38f),0,j<2?-std::max(.75f,rootHeight):-.2f)));
    const Vec down=v(ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS(rider,game::vec(0,0,-.8f)))-center;
    return {at,rez85::flight::unit(down)};
}
static void glow(Vec at,float power){
    // A small screen-projected luminous core remains visible if the native emitter rejects its asset.
    float sx{},sy{};
    if(!at.finite()||!game::worldToScreen(gv(at),&sx,&sy)||sx<0||sx>1||sy<0||sy>1)return;
    for(int n=0;n<3;++n){
        const float size=float(12-3*n)*(.65f+.65f*power);
        const uint32_t colors[]={0x38A9FF35u,0x78DEFF80u,0xF2FCFFFFu};
        ui::rect(sx-ui::PX(size)*.5f,sy-ui::PY(size)*.5f,ui::PX(size),ui::PY(size),colors[n]);
    }
}
static void effects(double now){
    if(!thrusterFx||!attached())return;
    const bool native=fxReady();
    const bool canRetry=now>=fxDeadline;
    constexpr uint32_t core=0xC27BFEA1u;
    bool loaded=false;
    if(native){
        loaded=STREAMING::HAS_NAMED_PTFX_ASSET_LOADED(core)!=FALSE;
        if(!loaded&&canRetry){STREAMING::REQUEST_NAMED_PTFX_ASSET(core);fxDeadline=now+1;}
    }else if(!fxTried){fxTried=true;note("World particle natives unavailable; luminous core fallback");}
    bool changed=false;
    for(int j=0;j<4;++j){
        const auto nozzle=nozzlePoint(j);const Vec at=nozzle.at;
        if(!at.finite())continue;
        const auto angles=rez85::flight::exhaustAngles(nozzle.axis);
        const float k=game::rotIsDegrees()?57.2957795f:1.f;
        const Vector3 rot=directionalFx?gv(angles*k):game::vec(0,0,0);
        if(native&&fx[j]>0&&!GRAPHICS::DOES_PARTICLE_FX_LOOPED_EXIST(fx[j])){fx[j]=0;changed=true;}
        if(native&&loaded&&fx[j]<=0&&canRetry&&fxAttempts[j]<3){
            // Known world-loop effect in the existing sandbox. Try torch, then verified electrical sparks.
            const char* name=(j<2&&fxAttempts[j]==0)?"ent_amb_fire_torch":"ent_amb_electric_sparks_lrg";
            ++fxAttempts[j];
            GRAPHICS::USE_PARTICLE_FX_ASSET(int(core));
            fx[j]=vh::invoke<int>(0x98DF1D7AC33CD18Cull,int(util::joaat(name)),gv(at),rot,j<2?.65f:.30f,FALSE,FALSE,FALSE,FALSE,0);
            note(util::fmt("REZ85 world nozzle %d effect %s handle=%d",j,name,fx[j]));
            changed=changed||fx[j]>0;fxDeadline=now+1;
            if(fx[j]>0&&game::nativeOk(0x9E39EF33DC678603ull))GRAPHICS::SET_PARTICLE_FX_LOOPED_COLOUR(fx[j],.3f,.8f,1.f,FALSE);
            if(directionalFx&&fx[j]>0&&game::nativeOk(0xDCB08FAB77879189ull))
                GRAPHICS::SET_PARTICLE_FX_LOOPED_ALPHA(fx[j],j<2?.72f:.80f);
        }
        if(native&&fx[j]>0){
            // World-space offsets are updated from the actual animated joint every tick.
            GRAPHICS::SET_PARTICLE_FX_LOOPED_OFFSETS(fx[j],gv(at),rot);
            if(game::nativeOk(0x672F6C48E561E3F2ull))
                GRAPHICS::SET_PARTICLE_FX_LOOPED_SCALE(fx[j],directionalFx?((j<2?.27f:.14f)+(j<2?.60f:.30f)*effectPower):(j<2?.54f:.25f)*(1+.65f*effectPower));
        }
        if(!ui::isOpen()&&(!directionalFx||fx[j]<=0))glow(at,effectPower);
        vh::invoke<void>(0xF206D80B2D261FB3ull,gv(at),95,205,255,j<2?1.35f:.7f,(j<2?5.f:2.f)*(1+effectPower));
        if(directionalFx&&nozzle.axis.norm()>.9f){
            // A small blue-white light along the exhaust, not a HUD sprite. The native
            // particles still own their trails and visibility.
            Vec tip=at+nozzle.axis*((j<2?.24f:.10f)*(1+effectPower));
            vh::invoke<void>(0xF206D80B2D261FB3ull,gv(tip),165,225,255,j<2?.48f:.23f,(j<2?2.2f:1.1f)*effectPower);
        }
    }
    if(changed&&!journal()){stopEffects();landing=emergency=true;}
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
static void releaseLimbs(){
    if(limbReady||poseStarted>0)bodyshape::armorPoseSet(Ped{},0,0,0,0,0);
    limbReady=false;poseStarted=0;
}
static bool cleanup(){
    releaseLimbs();
    stopChase();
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
    if(propOwned()||(!prop.valid()&&!hasEffects()))stopEffects();
    else if(hasEffects()){for(int& h:fx)h=0;note("Particle owner not verified; skipped stale handles");}
    stopClip();
    if(prop.valid()){
        const auto id=carrierdiag::identity(prop,false);
        if(id==carrierdiag::Identity::Unknown)return false;
        if(id==carrierdiag::Identity::Owned&&!game::deleteEntity(prop))return false;
    }
    prop={};rider={};air=landing=moved=detachIssued=emergency=false;requested=false;
    lastTick=nextLog=landSince=missSince=fxDeadline=nextHold=0;fxTried=false;worldFloor=false;for(int& n:fxAttempts)n=0;for(int& n:boneIndexCache)n=-2;effectPower=.5f;presentationSpeed=0;cameraGrace.reset();chaseTried=false;chaseLastPlayerValid=false;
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
static bool key(int k){
    auto held=[](int v){return ui::keyDown(v)||(GetAsyncKeyState(v)&0x8000)!=0;};
    if(k==VK_CONTROL)return held(k)||held(VK_LCONTROL)||held(VK_RCONTROL);
    if(k==VK_SHIFT)return held(k)||held(VK_LSHIFT)||held(VK_RSHIFT);
    if(k==VK_MENU)return held(k)||held(VK_LMENU)||held(VK_RMENU);
    return held(k);
}
static void blockFlightKeys(){
    // The menu already obtains real keyboard state from ViceHook's handler, independently of
    // its GetAsyncKeyState hook. Block only the consumed keys for the next game frame.
    using BlockKey=void(*)(int);
    static const auto blockKey=[](){
        HMODULE h=GetModuleHandleW(L"ViceHook.dll");
        return h?reinterpret_cast<BlockKey>(GetProcAddress(h,"blockGameKey")):nullptr;
    }();
    auto consume=[&](int k){if(blockKey)blockKey(k);else pads::blockKey(k);};
    for(int k:{int('W'),int('A'),int('S'),int('D'),int('Q'),int('E'),int('R'),int('X'),int('7'),VK_SPACE,VK_CONTROL,VK_LCONTROL,VK_RCONTROL,VK_SHIFT,VK_LSHIFT,VK_RSHIFT})consume(k);
}
static const char* context(bool requireCamera=true){
    if(!riderOwned()||!PLAYER::IS_PLAYER_PLAYING(game::player()))return "player changed/not playing";
    if(PLAYER::IS_PLAYER_ONLINE())return "online guard";
    if(ENTITY::IS_ENTITY_DEAD(rider)||PED::IS_PED_IN_ANY_VEHICLE(rider,0,0,0))return "dead/in vehicle";
    if(ENTITY::IS_ENTITY_IN_WATER(rider)||noclip::active()||freecam::active()||teleport::busy()||player::state().freeze)return "movement context changed";
    if(!CAM::IS_SCREEN_FADED_IN()||(requireCamera&&!CAM::IS_GAMEPLAY_CAM_RENDERING()&&!chaseRendering()))return "gameplay camera unavailable";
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
    const int options=3-poseChoice;
    for(int attempt=0;attempt<options&&!confirmed;++attempt){
        const int choice=attempt+poseChoice;
        const int dh=choice==0?neutralDict():choice==1?relaxedDict():carrierdiag::dictHash();
        const int ch=choice<2?relaxedClip():carrierdiag::clipHash();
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
        if(confirmed){note(choice==0?"Neutral arms/feet pose playback confirmed":choice==1?"Relaxed pose playback confirmed":"Proven stretch playback confirmed");break;}
        stopClip();if(!journal()){fail("Could not journal clip cleanup");return;}WAIT(0);
    }
    if(!confirmed){fail("Player did not confirm native animation");return;}
    // The validated NPC clip changes the observed root height (~.43m in the user's log).
    // Recalibrate after clip playback, rather than mistaking root motion for a failed attachment.
    const Vec settled=v(game::coords(rider));
    if(!ground(settled,gz)||settled.z-gz<.10f||settled.z-gz>1.8f){fail("Animated ground height unavailable");return;}
    rootHeight=settled.z-gz;
    float mapZ{};worldFloor=ground(settled,mapZ,1,20.f)&&std::abs(mapZ-gz)<.25f;
    note(util::fmt("REZ85 PLAYER CARRIER BETA4 world-floor=%d",int(worldFloor)));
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
            if(hold<0)hold=util::now();
            if(limbPose&&!limbReady){poseStarted=util::now();limbReady=bodyshape::armorPoseSet(rider,1,0,0,0,0);}
            if(util::now()-hold>=.40)break;
        }else hold=-1;
        WAIT(0);
    }
    if(hold<0||util::now()-hold<.40){fail("Player did not follow and hold");return;}
    // Capture the verified neutral clip while already attached, without altering the lift gate.
    // Capture is bounded and may fail on a different build. Flight never requires this hook.
    motion.start(yaw);origin=base;lastGoal=v(game::coords(rider));
    preparing=false;air=true;landing=false;emergency=false;lastTick=util::now();nextLog=lastTick;
    poseStarted=limbPose?lastTick:0;
    if(limbReady)note("BETA4 limb capture verified in lift gate");
    say("Player lift + native clip verified. 7 or REZ menu: land");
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
         ((animDict==relaxedDict()||animDict==neutralDict())&&animClip==relaxedClip()))){animOwned=false;note("Unrecognized clip in journal");}
    if(propOwned()&&riderOwned()){
        // A camera can be cached only for the same process and verified rider/prop.
        chaseCam=ini.geti("chaseCam",-1);stopChase(true);
        for(int j=0;j<4;++j)fx[j]=ini.geti(util::fmt("fx%d",j),0);
        stopEffects();journal();
    }
    if(riderOwned()){origin=v(game::coords(rider));motion.start(game::heading(rider));}
    rotationScale=ini.getf("rotationScale",0);
    if(rotationScale!=1.f&&std::abs(rotationScale-57.2957795f)>.01f)rotationScale=0;
    lastTick=util::now();
    say("Same-session carrier recovery; landing");
}
static void tick(){
    if((preparing||(!journalFault&&prop.valid()&&rider.valid()&&attached()))&&focus()){
        blockFlightKeys();if(padConnected)pads::keepCameraPad(chaseCam>=0);
    }
    if(preparing||!occupied()||journalFault)return;
    if(!riderOwned()){
        releaseLimbs();if(chaseCam>=0){stopChase();journal();}
        // If the original ref no longer exists then no player remains attached to this carrier.
        if(!rider.valid()||!game::exists(rider)){finish("Player reference gone");}
        else if(status!="Player changed; restart game"){say("Player changed; restart game");}
        return;
    }
    if(!attached()){
        releaseLimbs();if(chaseCam>=0){stopChase();journal();}
        if(ENTITY::IS_ENTITY_ATTACHED(rider)){if(status!="Unexpected parent; restart game")say("Unexpected parent; restart game");return;}
        finish(detachIssued?"Landed":"Attachment released");return;
    }
    if(PLAYER::IS_PLAYER_ONLINE()||!PLAYER::IS_PLAYER_PLAYING(game::player())||!CAM::IS_SCREEN_FADED_IN()){
        releaseLimbs();if(chaseCam>=0){stopChase();journal();}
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
        const char* why=context(false);
        if(why||!playing()||PED::IS_PED_FALLING(rider)||PED::IS_PED_RAGDOLL(rider)){
            landing=emergency=true;motion.brake();say(std::string("Recovering: ")+(why?why:"clip/falling/ragdoll gate"));
        }else{
            updateChase(p,presentationSpeed,dt,now,focus());
            if(journalFault)return;
            // Temporary focus/transition: hold the carrier still; recover only after a
            // sustained camera loss. No movement is integrated during the gap.
            const bool camReady=CAM::IS_GAMEPLAY_CAM_RENDERING()||chaseRendering();
            const auto gap=cameraGrace.tick(camReady,now);
            if(gap==rez85::flight::CameraGap::Hold){motion.brake();presentationSpeed=0;hold("Camera transition: holding",now);return;}
            if(gap==rez85::flight::CameraGap::Recover){
                landing=emergency=true;motion.brake();say("Recovering: sustained gameplay camera loss");
            }
        }
    }
    if((landing||emergency||unloading)&&chaseCam>=0){stopChase();journal();}
    float gz{};
    const bool known=floorProbe(p,gz,landing||emergency||unloading);
    if(emergency||unloading)releaseLimbs();
    if(!known&&(landing||emergency||unloading)){hold("Landing surface not verified; holding",now);return;}
    if(emergency||unloading){
        if(hasEffects()){stopEffects();journal();}
        // A known surface directly below, bounded descent. No unsafe detach at altitude.
        float dz=p.z-gz-rootHeight;
        if(dz<=.15f){finish("Recovery landing");return;}
        const Vec d{0,0,-std::min(dz-.07f,std::min(dt,.05f)*2.f)};
        if(clearPath(p,d,true)&&moveProp(c+d,game::heading(rider),0,0)){lastGoal=p+d;moved=true;}
        return;
    }
    Input i{};i.position=p;i.origin=origin;i.dt=dt;i.ground=gz;i.groundKnown=known;i.rootHeight=rootHeight;
    const auto r=CAM::GET_GAMEPLAY_CAM_ROT(2);
    i.yaw=landing?game::heading(rider):(chaseCam>=0?chaseYaw:r.z*(game::rotIsDegrees()?.01745329252f:1.f));
    i.focus=focus();i.land=landing;
    if(!i.focus&&!landing)motion.brake();
    if(i.focus){i.forward=float(key('W')-key('S'));i.strafe=float(key('D')-key('A'));
        i.vertical=float((key(VK_SPACE)||key('E'))-(key(VK_CONTROL)||key('Q')));i.boost=key(VK_SHIFT)||key('R');i.brake=key('X');
        if(padConnected){
            auto analog=rez85::flight::stick(float(pad.lx)/32767.f,float(pad.ly)/32767.f);
            if(std::abs(analog.y)>std::abs(i.forward))i.forward=analog.y;if(std::abs(analog.x)>std::abs(i.strafe))i.strafe=analog.x;
            const float vert=float((pad.buttons&0x1000)!=0||pad.rightTrigger>128)-float((pad.buttons&0x2000)!=0||pad.leftTrigger>128);
            if(std::abs(vert)>std::abs(i.vertical))i.vertical=vert;
            i.boost=i.boost||rez85::flight::controllerBoost(pad.buttons);i.brake=i.brake||(pad.buttons&0x4000)!=0; // L3, X/Square
        }
    }
    auto s=motion.tick(i);
    if(!s.valid){motion.brake();return;}
    const float thrust=landing?.22f:(i.boost?1.f:(.35f+.25f*std::abs(i.vertical)+.25f*std::hypot(i.forward,i.strafe)));
    effectPower+=(rez85::flight::clamp(thrust,0,1)-effectPower)*(1-std::exp(-5.f*std::min(dt,.05f)));
    if(poseStarted>0){
        if(!limbReady){
            if(now-poseStarted<3&&!landing&&std::abs(s.pitch)<.14f&&std::abs(s.bank)<.14f){
                limbReady=bodyshape::armorPoseSet(rider,1,0,0,0,0);
                if(limbReady){poseStarted=now;note("BETA4 limb capture verified");}
            }else{note("BETA4 limb capture unavailable; native pose retained");releaseLimbs();}
        }else{
            float blend=rez85::flight::clamp(float(now-poseStarted)*1.6f,0,1);
            if(landing)blend*=rez85::flight::clamp((known?p.z-gz-rootHeight:0.f)/1.5f,0,1);
            if(!bodyshape::armorPoseSet(rider,adaptivePose?5:4,s.pitch,s.bank,blend,float(now-poseStarted))){
                note("BETA4 limb pose lost; native pose retained");releaseLimbs();
            }
        }
    }
    if(!landing||effectPower>.24f)effects(now);else if(hasEffects()){stopEffects();journal();}
    if(journalFault)return;
    if(s.touchdown){
        if(!landSince)landSince=now;
        if(now-landSince>.18){finish("Landed");return;}
    }else landSince=0;
    // Unknown ground no longer blocks ascent/level flight. Descent and landing still require a fresh verified surface.
    float rejectedFloor=0;bool rejectedFloorKnown=false;
    auto safe=[&](Vec d){
        pathWhy="Path clear";lastObstacle={};
        if(d.norm()<=.001f)return true;
        float g2{};
        const bool destKnown=floorProbe(p+d,g2,landing);
        rejectedFloor=g2;rejectedFloorKnown=destKnown;
        if(d.z<0&&!destKnown){pathWhy="Descent surface unknown";return false;}
        if(destKnown&&p.z+d.z-g2-rootHeight<(landing?.02f:.30f)){
            // Permit only a vertical escape that improves verified clearance; never move into terrain.
            if(landing||d.z<=0||std::hypot(d.x,d.y)>.001f||!known||p.z+d.z-g2<=p.z-gz){
                pathWhy="Terrain clearance";return false;
            }
        }
        return clearPath(p,d,d.z<0);
    };
    if(!safe(s.delta)){
        const RayHit first=lastObstacle;const char* reason=pathWhy;
        bool escaped=false;
        const float firstFloor=rejectedFloor;const bool firstKnown=rejectedFloorKnown;
        if(!landing&&known&&firstKnown&&std::strcmp(reason,"Terrain clearance")==0&&std::hypot(s.delta.x,s.delta.y)>.005f){
            // Trace a bounded purely upward escape. No collider or ground bypass, no blind step off roofs.
            float lift=rez85::flight::clearanceLift(p.z,gz,firstFloor,rootHeight,dt,i.vertical);
            lift=std::min(lift,std::max(0.f,origin.z+rez85::flight::maxHeight-p.z));
            if(lift>.005f&&safe({0,0,lift})){s.delta={0,0,lift};motion.brake();escaped=true;
                if(now>=nextHold){note(util::fmt("Terrain rise: bounded clearance lift %.3f",lift));nextHold=now+1;}}
        }
        if(!landing&&!escaped){
            // Try a tangent to the actual blocker, then independently safe requested components.
            Vec candidates[]={rez85::flight::tangent(s.delta,first.normal),{0,0,s.delta.z},{s.delta.x,s.delta.y,0},
                {s.delta.x,0,0},{0,s.delta.y,0}};
            for(Vec d:candidates){
                if(d.norm()<.005f)continue;
                if(d.z>0&&i.vertical<=0)continue;
                if(d.z<0&&i.vertical>=0)continue;
                // A tangent can alter the horizontal direction. Respect the launch radius independently.
                if(std::hypot(p.x+d.x-origin.x,p.y+d.y-origin.y)>rez85::flight::maxRadius&&
                   std::hypot(p.x+d.x-origin.x,p.y+d.y-origin.y)>std::hypot(p.x-origin.x,p.y-origin.y))continue;
                if(safe(d)){motion.brake();s.delta=d;s.pitch=s.bank=0;escaped=true;break;}
            }
        }
        if(!escaped){
            if(now>=nextHold)note(util::fmt("Blocked: %s normal=%.2f,%.2f,%.2f entity=%s currentFloor=%d/%.2f destinationFloor=%d/%.2f root=%.2f",
                reason,first.normal.x,first.normal.y,first.normal.z,first.e.valid()?"yes":"world/none",
                int(known),gz,int(firstKnown),firstFloor,rootHeight));
            hold(reason,now);return;
        }
    }
    if(landing)status="Landing";
    else if(s.heightLimited&&i.vertical>0)status="Launch altitude limit (100m)";
    else if(s.radiusLimited)status="Launch range limit (1200m)";
    else status="Flying";
    if(!moveProp(c+s.delta,s.yaw,s.pitch,s.bank)){landing=emergency=true;return;}
    moved=true;lastGoal=p+s.delta;
    presentationSpeed+=(std::hypot(s.delta.x,s.delta.y)/std::max(.001f,std::min(dt,.05f))-presentationSpeed)*rez85::flight::smoothAlpha(5,dt);
    if(now>=nextLog){
        nextLog=now+.5;note(util::fmt("air=%d land=%d h=%.2f clip=%d fall=%d pose=%.2f,%.2f step=%.3f",
            int(air),int(landing),known?p.z-gz-rootHeight:-1.f,int(playing()),int(PED::IS_PED_FALLING(rider)),s.pitch,s.bank,s.delta.norm()));
    }
    // Existing native light primitive: original temporary repulsor/boot effects, no third-party animation assets.
    auto light=[&](float x,float y,float z,float radius,float strength){
        auto q=ENTITY::GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS(rider,game::vec(x,y,z));
        vh::invoke<void>(0xF206D80B2D261FB3ull,q,105,210,255,radius,strength);
    };
    light(0,.23f,.4f,.55f,3.f+effectPower*2.f);
}
static void unload(){unloading=true;requestLand();if(!preparing&&occupied()){emergency=true;tick();}}
} // namespace carrierflight


