// Included inside namespace peds, after the portable probe header has been included at file scope.
// An opt-in, bounded NPC-only experiment. Not a flight controller. Never writes to the player.
namespace carrierdiag {
using rez85::probe::Command;
using rez85::probe::Observation;
using rez85::probe::Phase;
using rez85::probe::Probe;
using rez85::probe::Result;
using rez85::probe::Vec;
static Ped helper{};
static Object carrier{};
static bool running=false, cancel=false, recovered=false, journalFault=false, unloading=false;
static std::string status="Not run", report;
static constexpr wchar_t journalName[]=L"rez85-carrier-state.ini";
static constexpr wchar_t reportName[]=L"REZ85-CARRIER-REPORT.txt";
// A normal ambient humanoid and small prop from the pinned menu's model catalogue.
// No suit payload, story ped or third party asset is needed.
static uint64_t pedKey(){return util::modelKey("a_m_m_aa_corporate_formal_mixed_high_00");}
static uint64_t propKey(){return util::modelKey("prop_am_cup_paper_01a");}
static Vec asVec(Vector3 v){return {v.x,v.y,v.z};}
static bool finite(Vector3 v){return rez85::probe::finite(asVec(v));}
static std::string refText(Entity e){
    return util::fmt("%016llx:%016llx",(unsigned long long)e.a,(unsigned long long)e.b);
}
static bool parseRef(const std::string& s,Entity& e){
    if(s.size()!=33||s[16]!=':')return false;
    auto part=[&](size_t start,uint64_t& out){
        out=0;
        for(size_t i=start;i<start+16;++i){
            const char c=s[i];
            unsigned n;
            if(c>='0'&&c<='9')n=unsigned(c-'0');
            else if(c>='a'&&c<='f')n=unsigned(c-'a'+10);
            else if(c>='A'&&c<='F')n=unsigned(c-'A'+10);
            else return false;
            out=(out<<4)|n;
        }
        return true;
    };
    return part(0,e.a)&&part(17,e.b);
}
static void note(const std::string& s){
    util::log("REZ85 CARRIER: %s",s.c_str());
    // Cap even pathological frame/log rates.
    if(report.size()<96*1024)report+=s+"\n";
}
static bool journal(){
    util::Ini ini;
    ini.set("format","1");
    ini.set("session",util::gameSessionId());
    ini.set("helper",refText(helper));ini.set("carrier",refText(carrier));
    return !util::gameSessionId().empty() &&
        ini.save(util::dataDir()+journalName,"# ReZ disposable carrier probe; full refs, same game session only.\n");
}
enum class Identity { Gone, Owned, Unknown };
static Identity identity(Entity e,bool ped){
    if(!e.valid()||!game::exists(e))return Identity::Gone;
    if(e==game::me()||e==game::vehicle()||
       game::modelOf(e)!=(ped?pedKey():propKey()))return Identity::Unknown;
    if(ped){
        if(!ENTITY::IS_ENTITY_A_PED(e)||PED::IS_PED_A_PLAYER(e))return Identity::Unknown;
    }else if(!ENTITY::IS_ENTITY_AN_OBJECT(e))return Identity::Unknown;
    return Identity::Owned;
}
// No global enumeration, deletion by model, player attachment, or loader-lock native calls.
// A reference returned from the spawn is the ownership record; recovery also requires the exact
// session, both opaque reference words, expected model and entity kind.
static bool cleanup(){
    auto h=identity(helper,true),c=identity(carrier,false);
    if(h==Identity::Gone)helper=Ped{};
    if(c==Identity::Gone)carrier=Object{};
    if(h==Identity::Owned){
        if(c==Identity::Owned&&ENTITY::IS_ENTITY_ATTACHED_TO_ENTITY(helper,carrier)&&
           ENTITY::GET_ENTITY_ATTACHED_TO(helper)==carrier)ENTITY::DETACH_ENTITY(helper,FALSE,FALSE);
        // The only deletion target is the disposable helper, never any other attached entity.
        game::deleteEntity(helper);
    }
    if(c==Identity::Owned){
        // If the helper still exists, do not delete its current attachment parent underneath it.
        if(!helper.valid()||identity(helper,true)==Identity::Gone)game::deleteEntity(carrier);
    }
    if(identity(helper,true)==Identity::Gone)helper=Ped{};
    if(identity(carrier,false)==Identity::Gone)carrier=Object{};
    const bool saved=journal();
    journalFault=!saved;
    return !helper.valid()&&!carrier.valid()&&saved;
}
static bool occupied(){return running||helper.valid()||carrier.valid()||journalFault;}
static void resultFile(const std::string& final){
    status=final;note(final);
    if(!util::writeFile(util::dataDir()+reportName,report))
        util::log("REZ85 CARRIER: could not write report; see ViceHook.log");
    util::notify("Carrier probe: %s",final.c_str());
}
static bool cleanupBounded(){
    for(int i=0;i<6;++i){
        if(cleanup())return true;
        WAIT(0);
    }
    return false;
}
static bool nativesReady();
static void recover(){
    if(recovered||!game::exists(game::me()))return;
    recovered=true;
    const auto path=util::dataDir()+journalName;
    if(!util::fileExists(path))return;
    util::Ini ini;
    if(!ini.load(path)){journalFault=true;status="Unreadable cleanup journal";return;}
    if(util::gameSessionId().empty()){journalFault=true;status="No session ID";return;}
    if(ini.get("session")!=util::gameSessionId()){
        // New process: old native references have no ownership meaning.
        if(!journal())journalFault=true;
        return;
    }
    if(ini.get("format")!="1"||!parseRef(ini.get("helper"),helper)||!parseRef(ini.get("carrier"),carrier)){
        helper=Ped{};carrier=Object{};journalFault=true;status="Invalid cleanup journal";return;
    }
    if(!helper.valid()&&!carrier.valid())return;
    report="ReZ carrier probe cleanup after a plugin reload\n";
    note("Found disposable reference(s) from this exact game session");
    const bool ok=nativesReady()&&cleanup(); // UI fiber, no waits. User can request further cleanup.
    resultFile(ok?"Recovered and cleaned up":"Cleanup unverified; restart the game");
}
static bool nativesReady(){
    // Required API ids verified against the pinned SDK header at build time as well.
    for(const uint64_t id: {
        0x54F86920946442C7ull,0x6B68FAC1EAB5C3ADull,0x75A99B7EA928EC77ull,
        0x4071352C9B321629ull,0x40A63F48119529C5ull,0xD3651963B68394E5ull,
        0x53E25C7ADC65CCAEull,0x5EF7C058F31248D7ull,0x294E68AB82610485ull,
        0x9268240B607556B2ull,0x0E3B205C046D5EFDull,0xA7E3A4AAB81B1688ull,
        0xB68DFF497791C813ull,0xD1F0E9882BD42914ull,0xD225B15A307E896Eull,
        0x73934974EDACB3CBull,0x5C8A0210F5D85AB9ull,0x6DEF2C9A2589560Cull,
        0x6C660BB25792A0F9ull,0x18AFB44582A4E077ull,0xE2DA35F466854298ull,
        0x5ACC207E04945AEFull,0x53BB98DC221A3EDAull,0xF6740262543ACD06ull,
        0xBD224F14ACBC17C1ull,0x93551A734004CA67ull,
        0xF7D1A79123E63D77ull,0x42E65B68B32C7387ull,0x066C9A3A33F10EBFull,
        0x9CE61954D5D63565ull,
        0xB7CB1BED799F158Eull,0x0430B50DC8065BD9ull}){
        if(!game::nativeOk(id)){note(util::fmt("missing native %016llx",(unsigned long long)id));return false;}
    }
    return true;
}
static bool safe(Ped me,Vector3 origin){
    // Explicit user confirmation is required for offline free-roam / no active mission.
    // The published SDK has no verified general mission-state predicate.
    if(cancel||!game::exists(me)||game::me()!=me||!PLAYER::IS_PLAYER_PLAYING(game::player())||
       PLAYER::IS_PLAYER_ONLINE()||!CAM::IS_SCREEN_FADED_IN()||!CAM::IS_GAMEPLAY_CAM_RENDERING()||
       ENTITY::IS_ENTITY_DEAD(me)||PED::IS_PED_IN_ANY_VEHICLE(me,0,0,0)||
       ENTITY::IS_ENTITY_IN_AIR(me)||ENTITY::IS_ENTITY_IN_WATER(me)||
       PLAYER::GET_PLAYER_WANTED_LEVEL(me)>0||noclip::active()||freecam::active()||teleport::busy()||player::state().freeze)return false;
    auto p=game::coords(me);
    return finite(p)&&game::dist(p,origin)<=.65f&&ENTITY::GET_ENTITY_SPEED(me)<.35f;
}
static bool areaClear(){
    for(const auto& p:game::nearbyPeds(8.f,32))if(p!=helper)return false;
    for(const auto& v:game::nearbyVehicles(10.f,24))if(game::exists(v))return false;
    return true; // approximate nearby scan; user must also choose an empty open area
}
static const char* resultName(Result r){
    switch(r){
      case Result::Followed:return "Follow + hold passed";
      case Result::FollowedButFalling:return "Followed, but falling/ragdoll observed";
      case Result::Invalid:return "Context or ownership changed";
      case Result::TimedOut:return "Movement/hold timed out";
      case Result::LostAttachment:return "Attachment lost";
      case Result::ExcessMotion:return "Excess movement";
      case Result::HoldDrift:return "Hold drifted";
      case Result::Cancelled:return "Cancelled";
      default:return "Not completed";
    }
}
static void finish(const std::string& r){
    bool ok=cleanupBounded();
    resultFile(r+(ok?" | cleanup verified":" | cleanup UNVERIFIED; restart game"));
    running=false;cancel=false;
}
static void run(){
    status="Running - stay still";
    report="REZ85 native carrier trial 1\nNPC only; 0.5m X, 0.5m Z, 0.4s hold; no player writes\n";
    if(cancel){finish("Cancelled before spawn");return;}
    if(!nativesReady()){finish("Missing native; no spawn");return;}
    // Let the menu close before doing any game-camera checks.
    WAIT(250);
    const Ped me=game::me();const Vector3 origin=game::exists(me)?game::coords(me):Vector3{};
    if(!safe(me,origin)||!areaClear()){finish("Choose quiet flat offline free roam");return;}
    const Vector3 front=game::offset(me,0,4,0);
    Vector3 h=front,c=front;
    c.x+=.70f;
    float ground0{},groundH{},groundC{},groundEnd{};
    Vector3 end=c;end.x+=.5f;
    if(!finite(front)||!game::groundZ(origin,&ground0)||!game::groundZ(h,&groundH)||
       !game::groundZ(c,&groundC)||!game::groundZ(end,&groundEnd)||
       std::fabs(origin.z-ground0)>2.f||std::fabs(groundH-ground0)>.25f||
       std::fabs(groundC-groundH)>.15f||std::fabs(groundEnd-groundC)>.15f){
        finish("Flat-ground check failed");return;
    }
    h.z=groundH+std::clamp(origin.z-ground0,.15f,1.2f);
    c.z=groundC+.35f;
    if(!game::modelIsPed(pedKey())||!game::modelValid(propKey())){
        finish("Test model not available");return;
    }
    if(!journal()){finish("Cannot prepare cleanup journal");return;}
    // Both existing spawn calls wait on the menu worker fiber. No other fiber owns these refs.
    Ped hp{};
    bool made=game::createHelperPed(pedKey(),h,game::heading(me),&hp);
    if(made)helper=hp;
    // Even on a partial failure, only accept a reference if this exact spawn registered it as ours.
    else if(hp.valid()&&game::spawnedByKerosene(hp)&&identity(hp,true)==Identity::Owned)helper=hp;
    if(!journal()||!made||identity(helper,true)!=Identity::Owned){
        finish("Helper spawn failed");return;
    }
    ENTITY::SET_ENTITY_AS_MISSION_ENTITY(helper,TRUE,TRUE);
    PED::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS(helper,TRUE);
    if(!safe(me,origin)||!areaClear()){finish("Area changed after helper spawn");return;}
    Object op{};
    made=game::createObject(propKey(),c,&op);
    if(made)carrier=op;
    else if(op.valid()&&game::spawnedByKerosene(op)&&identity(op,false)==Identity::Owned)carrier=op;
    if(!journal()||!made||identity(carrier,false)!=Identity::Owned){
        finish("Carrier spawn failed");return;
    }
    ENTITY::SET_ENTITY_AS_MISSION_ENTITY(carrier,TRUE,TRUE);
    // Only the disposable prop is kinematic. The helper retains its gravity, animation and world collision.
    ENTITY::SET_ENTITY_HAS_GRAVITY(carrier,FALSE);
    ENTITY::FREEZE_ENTITY_POSITION(carrier,TRUE);
    note("spawned helper="+refText(helper)+" carrier="+refText(carrier));
    WAIT(120);
    Probe probe;
    double nextArea=0,nextLog=0;
    bool clear=true;
    for(;;){
        Observation o{};o.now=util::now();o.cancel=cancel;
        const bool context=safe(me,origin);
        if(context&&o.now>=nextArea){clear=areaClear();nextArea=o.now+.2;}
        o.safe=clear&&context;
        o.ownedAlive=identity(helper,true)==Identity::Owned&&identity(carrier,false)==Identity::Owned;
        if(o.ownedAlive){
            o.ped=asVec(game::coords(helper));o.carrier=asVec(game::coords(carrier));
            bool attached=ENTITY::IS_ENTITY_ATTACHED(helper)!=FALSE;
            o.attachedToExpected=attached&&ENTITY::IS_ENTITY_ATTACHED_TO_ENTITY(helper,carrier)&&ENTITY::GET_ENTITY_ATTACHED_TO(helper)==carrier;
            if(attached&&!o.attachedToExpected)o.safe=false;
            if(ENTITY::IS_ENTITY_DEAD(helper)||PED::IS_PED_IN_ANY_VEHICLE(helper,0,0,0))o.safe=false;
            o.falling=PED::IS_PED_FALLING(helper)||PED::IS_PED_RAGDOLL(helper);
        }
        const auto before=probe.phase();
        const auto cmd=probe.tick(o);
        if(cmd!=Command::None||probe.phase()!=before||o.now>=nextLog){
            nextLog=o.now+.10;
            note(util::fmt("phase=%d command=%d safe=%d owned=%d attached=%d fall_ragdoll=%d ped=%.3f,%.3f,%.3f prop=%.3f,%.3f,%.3f",
                int(before),int(cmd),int(o.safe),int(o.ownedAlive),int(o.attachedToExpected),int(o.falling),
                o.ped.x,o.ped.y,o.ped.z,o.carrier.x,o.carrier.y,o.carrier.z));
        }
        if(cmd==Command::DetachAndDeleteOwned){finish(resultName(probe.result()));return;}
        if(cmd==Command::AttachOwnedPed){
            // Preserve current placement by deriving local coordinates from the actual carrier transform.
            const auto offset=ENTITY::GET_OFFSET_FROM_ENTITY_GIVEN_WORLD_COORDS(carrier,game::coords(helper));
            if(!finite(offset)||rez85::probe::norm(asVec(offset))>2){finish("Attachment offset invalid");return;}
            // Same signature and flags as the existing Spooner native attachment path; child/parent
            // collision disabled by attachment flag only, not world collision. No task or pose override.
            ENTITY::ATTACH_ENTITY_TO_ENTITY(helper,carrier,0,offset,game::vec(0,0,0),FALSE,FALSE,FALSE,FALSE,2);
        }else if(cmd==Command::MoveHorizontal||cmd==Command::MoveVertical){
            auto dest=game::coords(carrier);
            if(cmd==Command::MoveHorizontal)dest.x+=.5f;else dest.z+=.5f;
            ENTITY::SET_ENTITY_COORDS_NO_OFFSET(carrier,dest,FALSE,FALSE,FALSE,-1.0f);
        }
        WAIT(0); // only game-observed poses from subsequent frames count as evidence
    }
}
static void start(){
    if(!recovered||unloading){util::notify("Wait until game is loaded");return;}
    if(occupied()||jobs::busy()){util::notify("Probe/cleanup or another job is busy");return;}
    if(!game::exists(game::me()))return;
    cancel=false;running=true;status="Queued";ui::close();
    if(!jobs::post("ReZ carrier trial",[]{run();})){running=false;status="Queue rejected";}
}
static void stop(){
    // Never race a worker suspended inside a native spawn. It checks cancellation on return.
    cancel=true;
}
static void unload(){
    if(unloading)return;
    unloading=true;stop();
    if(!running&&(helper.valid()||carrier.valid())&&nativesReady())cleanup();
}
static void cancelOrClean(){
    if(running){stop();util::notify("Cancelling carrier probe");return;}
    if(journalFault&&!helper.valid()&&!carrier.valid()){
        util::notify("Journal unreadable; restart game before retrying");return;
    }
    if(!occupied()){util::notify("No carrier probe to clean up");return;}
    if(!nativesReady()){util::notify("Cleanup natives unavailable; restart game");return;}
    running=true;
    if(!jobs::post("Carrier cleanup",[]{finish("Manual cleanup");}))running=false;
}
} // namespace carrierdiag
