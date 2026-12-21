// REZ flight v2: original procedural flight kinematics. No game/native dependencies.
#pragma once
#include <algorithm>
#include <cmath>
namespace rezflight {
struct Vec {
    float x=0,y=0,z=0;
    Vec operator+(Vec b) const {return {x+b.x,y+b.y,z+b.z};}
    Vec operator-(Vec b) const {return {x-b.x,y-b.y,z-b.z};}
    Vec operator*(float s) const {return {x*s,y*s,z*s};}
    float len() const {return std::sqrt(x*x+y*y+z*z);}
    bool finite() const {return std::isfinite(x)&&std::isfinite(y)&&std::isfinite(z);}
};
enum class Phase {Idle, Launch, Hover, Cruise, Land, Finished, Failed};
struct Input {
    float dt=0, yaw=0, pitch=0, forward=0, strafe=0, vertical=0, altitude=0;
    Vec position{};
    bool groundKnown=false, boost=false, land=false, grounded=false;
};
struct Output {
    Phase phase=Phase::Idle;
    Vec velocity{};
    float yaw=0,pitch=0,bank=0,thrust=0,poseBlend=0,clock=0;
};
inline float smooth(float v,float goal,float dt,float rate){return v+(goal-v)*(1-std::exp(-dt*rate));}
inline float angle(float v){return std::remainder(v,6.28318530718f);}
class Controller {
    Output o;
    Vec origin{};
    float floor=0,launchClock=0,landingClock=0,landStable=0;
public:
    void start(Vec p,float yaw,float height){
        o={};o.phase=Phase::Launch;o.yaw=angle(yaw);origin=p;floor=std::clamp(height,0.f,2.f);
        launchClock=landingClock=landStable=0;
    }
    Output tick(Input i){
        if(o.phase==Phase::Idle||o.phase==Phase::Finished||o.phase==Phase::Failed)return o;
        if(!i.position.finite()||!std::isfinite(i.dt)||!std::isfinite(i.yaw)||!std::isfinite(i.pitch)){
            o.phase=Phase::Failed;o.velocity={};return o;
        }
        if(i.dt<=0)return o;
        float dt=std::min(i.dt,.05f);o.clock+=dt;
        if(i.land&&o.phase!=Phase::Land){o.phase=Phase::Land;landingClock=landStable=0;}
        Vec target{};
        float clear=i.groundKnown?i.altitude-floor:0;
        if(o.phase==Phase::Launch){
            launchClock+=dt;
            float dz=i.position.z-origin.z;
            target.z=std::clamp((origin.z+4-i.position.z)*2.2f,1.4f,7.f);
            if(dz>=3.5f){o.phase=Phase::Hover;target={};}
            else if(launchClock>4.f){o.phase=Phase::Failed;o.velocity={};return o;}
        }else if(o.phase==Phase::Land){
            landingClock+=dt;
            // Never descend without a known surface. A stable touchdown ends flight.
            if(i.groundKnown){
                target.z=-std::clamp((clear-.07f)*1.5f,0.f,3.5f);
                if(clear<=.25f&&(i.grounded||clear<=.13f))landStable+=dt;else landStable=0;
                if(landStable>=.18f){o.phase=Phase::Finished;o.velocity={};return o;}
            }
            // Stay controllable rather than release in mid-air after a timeout.
            if(landingClock>12.f){o.phase=Phase::Hover;landingClock=0;target={};}
        }else{
            float p=std::clamp(i.pitch,-.95f,.95f);
            Vec f{-std::sin(i.yaw)*std::cos(p),std::cos(i.yaw)*std::cos(p),std::sin(p)};
            Vec r{std::cos(i.yaw),std::sin(i.yaw),0};
            Vec d=f*std::clamp(i.forward,-1.f,1.f)+r*std::clamp(i.strafe,-1.f,1.f);
            float n=std::hypot(d.x,d.y);
            if(n>1)d=d*(1/n);
            float speed=i.boost?48.f:24.f;
            target={d.x*speed,d.y*speed,std::clamp(d.z*speed+std::clamp(i.vertical,-1.f,1.f)*8.f,-8.f,9.f)};
            o.phase=std::hypot(target.x,target.y)>1?Phase::Cruise:Phase::Hover;
        }
        if(!i.groundKnown)target.z=std::max(0.f,target.z);
        else if(target.z<0)target.z=std::max(target.z,-std::max(0.f,clear-.10f)*2.f);
        Vec delta=target-o.velocity;
        float maxDelta=(target.len()<o.velocity.len()?35.f:24.f)*dt;
        float len=delta.len();if(len>maxDelta)delta=delta*(maxDelta/len);
        o.velocity=o.velocity+delta;
        if(!i.groundKnown||clear<=.10f)o.velocity.z=std::max(0.f,o.velocity.z);
        float horizontal=std::hypot(o.velocity.x,o.velocity.y);
        float goal=horizontal>1?std::atan2(-o.velocity.x,o.velocity.y):i.yaw;
        float diff=angle(goal-o.yaw);
        o.yaw=angle(o.yaw+std::clamp(diff,-3.4f*dt,3.4f*dt));
        float lean=o.phase==Phase::Cruise?-std::clamp(horizontal/26.f,0.f,1.f)*1.22f:0;
        float roll=o.phase==Phase::Cruise?std::clamp(-diff*.55f,-.52f,.52f):0;
        o.pitch=smooth(o.pitch,lean,dt,5);o.bank=smooth(o.bank,roll,dt,6);
        o.thrust=smooth(o.thrust,std::clamp(.35f+o.velocity.len()/44.f,0.f,1.f),dt,6);
        o.poseBlend=smooth(o.poseBlend,o.phase==Phase::Land?std::clamp(clear/1.5f,0.f,1.f):1.f,dt,6);
        return o;
    }
};
}
