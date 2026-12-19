// REZ Iron Man gameplay controller (original Mark XLVI filename). No game hooks here.
// Asset/rig readiness is mandatory: an ordinary character cannot enter suit mode.
#pragma once
#include <algorithm>
#include <cmath>

namespace mk46 {
struct Vec {
    float x=0, y=0, z=0;
    Vec operator+(Vec b) const { return {x+b.x,y+b.y,z+b.z}; }
    Vec operator*(float k) const { return {x*k,y*k,z*k}; }
    float length() const { return std::sqrt(x*x+y*y+z*z); }
    bool finite() const { return std::isfinite(x)&&std::isfinite(y)&&std::isfinite(z); }
};
enum class Mode { Off, Assembling, Grounded, Hover, Cruise, Landing };
struct Config {
    float assemblySeconds=2, hoverSpeed=16, cruiseSpeed=45, boostSpeed=90;
    float responseSeconds=0.3f, landingSpeed=5, repulsorCooldown=0.22f;
    float beamChargeSeconds=1.1f;
};
struct Input {
    float dt=0;
    bool assetReady=false, rigReady=false, playerValid=true, alive=true;
    bool grounded=true, groundKnown=false, paused=false, blocked=false;
    float altitude=0;
    Vec move; // normalized world direction from a checked camera basis + ascent input
    bool suitUp=false, suitDown=false, takeoff=false, land=false, boost=false;
    bool repulsor=false, unibeam=false, faceplate=false;
};
struct Output {
    Mode mode=Mode::Off;
    Vec velocity;
    float deployment=0, faceplate=0, charge=0, reactor=100, heat=0;
    bool applyFlight=false, restoreFlight=false, handPulse=false, chestPulse=false, overheated=false;
};
class Controller {
    Config cfg;
    Mode mode=Mode::Off;
    Vec velocity;
    float deploy=0, mask=0, reactor=100, heat=0, shotWait=0, charge=0;
    bool maskOpen=false, hot=false, disarmOnLanding=false;
    static bool flight(Mode m) { return m==Mode::Hover||m==Mode::Cruise||m==Mode::Landing; }
    Output current() const { return {mode,velocity,deploy,mask,charge,reactor,heat,false,false,false,false,hot}; }
    Output reset() {
        const bool restore=flight(mode);
        mode=Mode::Off; velocity={}; deploy=mask=charge=0;
        maskOpen=hot=disarmOnLanding=false; reactor=100; heat=shotWait=0;
        auto out=current(); out.restoreFlight=restore; return out;
    }
public:
    explicit Controller(Config config={}) : cfg(config) {}
    Output tick(const Input& in) {
        if (!in.playerValid||!in.alive||!in.assetReady||!in.rigReady) return reset();
        if (in.paused||!std::isfinite(in.dt)||in.dt<=0) return current();
        // A stall never becomes a large physics impulse or a free charged attack.
        const float dt=std::min(in.dt,0.05f);
        const bool wasFlying=flight(mode);
        if (in.suitUp&&mode==Mode::Off&&in.grounded) { mode=Mode::Assembling; deploy=0; }
        if (in.suitDown) {
            if (flight(mode)&&!in.grounded) { mode=Mode::Landing; disarmOnLanding=true; }
            else return reset();
        }
        if (mode==Mode::Off) return current();
        if (mode==Mode::Assembling) {
            deploy=std::min(1.f,deploy+dt/std::max(0.1f,cfg.assemblySeconds));
            if (deploy>=1) mode=Mode::Grounded;
            return current();
        }
        if (in.faceplate) maskOpen=!maskOpen;
        const float maskTarget=maskOpen?1.f:0.f;
        mask+=std::clamp(maskTarget-mask,-dt*2.5f,dt*2.5f);
        if (in.takeoff&&mode==Mode::Grounded&&!hot) { mode=Mode::Hover; velocity={0,0,2}; maskOpen=false; }
        if (in.land&&flight(mode)) mode=Mode::Landing;
        if (in.grounded&&flight(mode)&&!in.takeoff) {
            mode=Mode::Grounded; velocity={};
            if (disarmOnLanding) { auto out=reset(); out.restoreFlight=true; return out; }
        }
        shotWait=std::max(0.f,shotWait-dt);
        // Thermal lock has hysteresis so a hot suit does not switch modes each frame.
        heat=std::max(0.f,heat-dt*(flight(mode)?6.f:15.f));
        if (hot&&heat<=45) hot=false;
        reactor=std::min(100.f,reactor+dt*(flight(mode)?4.f:12.f));
        auto out=current();
        if (in.repulsor&&!in.blocked&&!hot&&shotWait<=0&&reactor>=6) {
            reactor-=6; heat=std::min(100.f,heat+12); shotWait=cfg.repulsorCooldown;
            charge=0; out.handPulse=true;
        }
        if (in.unibeam&&!in.repulsor&&!in.blocked&&!hot&&reactor>=35) {
            charge=std::min(1.f,charge+dt/std::max(0.1f,cfg.beamChargeSeconds));
            if (charge>=1) {
                reactor-=35; heat=std::min(100.f,heat+48); charge=0;
                out.chestPulse=true; shotWait=std::max(shotWait,0.7f);
            }
        } else charge=0;
        if (heat>=99) hot=true;
        if (flight(mode)) {
            Vec direction=in.move.finite()?in.move:Vec{};
            const float len=direction.length(); if (len>1) direction=direction*(1/len);
            Vec target;
            if (mode==Mode::Landing||hot) {
                // Remain controlled while cooling; never cut lift and drop the player.
                mode=Mode::Landing;
                const float descent=(in.groundKnown&&std::isfinite(in.altitude)&&in.altitude<4)?1.5f:cfg.landingSpeed;
                target={direction.x*4,direction.y*4,-descent};
            } else {
                const bool moving=direction.length()>0.05f;
                mode=moving?Mode::Cruise:Mode::Hover;
                const bool boost=in.boost&&moving&&reactor>2;
                const float speed=boost?cfg.boostSpeed:(mode==Mode::Cruise?cfg.cruiseSpeed:cfg.hoverSpeed);
                target=direction*speed;
                if (boost) { reactor=std::max(0.f,reactor-dt*7); heat=std::min(100.f,heat+dt*12); }
            }
            // Exponential response is stable at different frame rates; collisions remain an adapter concern.
            const float k=1-std::exp(-dt/std::max(0.05f,cfg.responseSeconds));
            velocity=velocity*(1-k)+target*k;
        } else velocity={};
        if (heat>=99) hot=true;
        out.mode=mode; out.velocity=velocity; out.deployment=deploy; out.faceplate=mask;
        out.charge=charge; out.reactor=reactor; out.heat=heat; out.overheated=hot;
        out.applyFlight=flight(mode); out.restoreFlight=wasFlying&&!flight(mode);
        return out;
    }
};
} // namespace mk46
