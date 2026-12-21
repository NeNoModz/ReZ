#pragma once
#include <algorithm>
#include <cmath>

// REZ85: original bounded carrier motion, independent of the native ABI.
namespace rez85::flight {
struct Vec {
    float x{},y{},z{};
    Vec operator+(Vec b) const{return {x+b.x,y+b.y,z+b.z};}
    Vec operator-(Vec b) const{return {x-b.x,y-b.y,z-b.z};}
    Vec operator*(float k) const{return {x*k,y*k,z*k};}
    float norm() const{return std::sqrt(x*x+y*y+z*z);}
    bool finite()const{return std::isfinite(x)&&std::isfinite(y)&&std::isfinite(z);}
};
inline float clamp(float v,float lo,float hi){return std::clamp(v,lo,hi);}
constexpr float maxHeight=100.f, maxRadius=1200.f;
constexpr unsigned takeoffChord=0x00c0; // L3 + R3, no weapon-wheel shoulder buttons
inline bool takeoffHeld(unsigned buttons){return (buttons&takeoffChord)==takeoffChord;}
// A small, verified vertical step only when a traversable rise infringes hover clearance.
// Caller must ray-test the entire alternative path and honor range/height limits.
inline float clearanceLift(float z,float currentFloor,float destFloor,float root,float dt,float vertical){
    if(!std::isfinite(z)||!std::isfinite(currentFloor)||!std::isfinite(destFloor)||
       !std::isfinite(root)||!std::isfinite(dt)||!std::isfinite(vertical)||dt<=0||vertical<-.05f)return 0;
    const float clear=z-currentFloor-root, rise=destFloor-currentFloor;
    if(clear<-.05f||clear>.85f||rise<-.08f||rise>.45f)return 0;
    return clamp(destFloor+root+.65f-z,0.f,std::min(dt,.05f)*4.f);
}
struct Input {
    Vec position{}, origin{};
    float dt{},ground{},rootHeight{},yaw{},forward{},strafe{},vertical{};
    bool groundKnown{}, boost{},land{},focus{},brake{};
};
struct Step { Vec delta{}; float yaw{},pitch{},bank{}; bool touchdown{},valid{},heightLimited{},radiusLimited{}; };
// Normalized radial deadzone preserves direction and the full analog range.
inline Vec stick(float x,float y){
    Vec a{x,y,0};if(!a.finite())return {};
    float n=a.norm();if(n<=.18f)return {};
    return a*(clamp((n-.18f)/.82f,0.f,1.f)/n);
}
inline float dot(Vec a,Vec b){return a.x*b.x+a.y*b.y+a.z*b.z;}
inline Vec tangent(Vec delta,Vec normal){
    if(!delta.finite()||!normal.finite()||normal.norm()<.5f)return {};
    normal=normal*(1/normal.norm());
    // Only remove the into-wall component; never redirect downward/upward or increase travel.
    Vec d=delta-normal*std::min(0.f,dot(delta,normal));
    d.z=clamp(d.z,std::min(0.f,delta.z),std::max(0.f,delta.z));
    if(d.norm()>delta.norm()&&d.norm()>0)d=d*(delta.norm()/d.norm());
    return d;
}
struct PadFrame {
    unsigned buttons{};
    float lx{},ly{},rx{},ry{},lt{},rt{};
};
inline PadFrame gameInputFrame(unsigned bits,const float axes[6]){
    PadFrame p{};
    constexpr unsigned gi[]={1,2,4,8,16,32,64,128,256,512,1024,2048,4096,8192};
    constexpr unsigned xi[]={0x10,0x20,0x1000,0x2000,0x4000,0x8000,1,2,4,8,0x100,0x200,0x40,0x80};
    for(unsigned j=0;j<14;j++)if(bits&gi[j])p.buttons|=xi[j];
    auto axis=[](float v){return std::isfinite(v)?clamp(v,-1,1):0.f;};
    p.lt=clamp(axis(axes[0]),0,1);p.rt=clamp(axis(axes[1]),0,1);
    p.lx=axis(axes[2]);p.ly=axis(axes[3]);p.rx=axis(axes[4]);p.ry=axis(axes[5]);return p;
}
class HoldChord{
    double since=-1;bool fired=false;
public:
    bool tick(bool down,bool enabled,double now){
        if(!down){since=-1;fired=false;return false;}
        if(!enabled||!std::isfinite(now)){since=-1;fired=true;return false;}
        if(fired)return false;
        if(since<0||now<since)since=now;
        if(now-since<.25)return false;
        fired=true;return true;
    }
};
// Original procedural limb curves in anatomical/object space; carrier already supplies root tilt.
// No clip replacement or root translation. Return bounded angles for only the visual limbs.
struct JointAngles{float x{},y{};bool used{};};
inline JointAngles carrierJoint(int slot,float pitch,float bank,float clock){
    if(!std::isfinite(pitch)||!std::isfinite(bank)||!std::isfinite(clock))return {};
    float t=clamp(-pitch/1.32f,0,1);t=t*t*(3-2*t);
    const float hover=1-t, turn=clamp(bank/.43f,-1,1);
    const float idle=.018f*std::sin(clock*2.5f)*hover;
    switch(slot){
    case 5:return {.035f*hover,0,true}; // chest
    case 7:return {.34f*t,-.10f*turn,true}; // chin forward in cruise
    case 10:return {-.18f-.30f*t+idle,.18f*hover+.07f+.08f*turn,true};
    case 11:return {-.18f-.30f*t-idle,-.18f*hover-.07f+.08f*turn,true};
    case 12:case 13:return {.10f+.16f*hover,0,true}; // elbows
    case 14:case 15:return {-.12f*hover+.08f*t,0,true}; // wrists
    case 16:return {.10f*hover-.035f*t,.045f*hover,true};
    case 17:return {.10f*hover-.035f*t,-.045f*hover,true};
    case 18:case 19:return {-.18f*hover-.055f*t,0,true};
    case 20:case 21:return {.11f*hover-.14f*t,0,true};
    default:return {};
    }
}
class Motion {
    Vec velocity{};
    float heading{},pitch{},bank{},previousForwardSpeed{};
public:
    void start(float yaw){velocity={};heading=yaw;pitch=bank=previousForwardSpeed=0;}
    void brake(){velocity={};}
    Step tick(const Input& i){
        Step s{};
        if(!i.position.finite()||!i.origin.finite()||!std::isfinite(i.dt)||i.dt<=0||
           !std::isfinite(i.yaw)||!std::isfinite(i.forward)||!std::isfinite(i.strafe)||
           !std::isfinite(i.vertical)||!std::isfinite(i.rootHeight)||
           (i.groundKnown&&!std::isfinite(i.ground))||(i.land&&!i.groundKnown)){brake();return s;}
        float dt=std::min(i.dt,.05f), clear=i.groundKnown?i.position.z-i.ground-i.rootHeight:100.f;
        Vec goal{};
        const float speed=i.boost?30.f:16.f;
        if(i.land){
            goal.z=-clamp(clear*1.6f,0.f,4.f);
        }else if(i.focus&&!i.brake){
            float f=clamp(i.forward,-1,1),r=clamp(i.strafe,-1,1);
            Vec d{-std::sin(i.yaw)*f+std::cos(i.yaw)*r,std::cos(i.yaw)*f+std::sin(i.yaw)*r,0};
            if(d.norm()>1)d=d*(1/d.norm());
            goal=d*speed;goal.z=clamp(i.vertical,-1,1)*6.f;
            if(i.groundKnown&&i.vertical>=-.05f&&d.norm()>.08f&&clear>=-.05f&&clear<.75f)
                goal.z=std::max(goal.z,clamp((.75f-clear)*4.5f,0.f,2.f));
        }
        if(i.brake&&!i.land)velocity={};
        Vec dv=goal-velocity;
        float limit=(goal.norm()<velocity.norm()?26.f:16.f)*dt;
        if(dv.norm()>limit)dv=dv*(limit/dv.norm());
        velocity=velocity+dv;
        // Landing is vertical, never continue the previous cruise during descent.
        if(i.land){velocity.x=velocity.y=0;velocity.z=std::min(0.f,velocity.z);}
        if(!i.groundKnown)velocity.z=std::max(0.f,velocity.z);
        const float floor=i.groundKnown?i.ground+i.rootHeight+(i.land?.06f:.45f):i.position.z;
        const float ceil=i.origin.z+maxHeight;
        Vec delta=velocity*dt;
        if(delta.norm()>1.25f)delta=delta*(1.25f/delta.norm());
        Vec next=i.position+delta;
        s.heightLimited=next.z>ceil;
        if(ceil<floor){next.z=i.position.z;velocity.z=0;}
        else {
        next.z=clamp(next.z,std::min(i.position.z,floor),std::max(i.position.z,ceil));
        if(next.z<floor&&next.z<i.position.z)next.z=i.position.z;
        if(next.z>ceil&&next.z>i.position.z)next.z=i.position.z;
        }
        Vec radial=next-i.origin;radial.z=0;
        if(radial.norm()>maxRadius){
            s.radiusLimited=true;
            // If the surface/host displaced us beyond the radius, stop outbound motion;
            // never snap back by a long step.
            const float old=std::hypot(i.position.x-i.origin.x,i.position.y-i.origin.y);
            if(radial.norm()>old){next.x=i.position.x;next.y=i.position.y;velocity.x=velocity.y=0;}
        }
        float horizontal=std::hypot(velocity.x,velocity.y);
        float desired=horizontal>.5f?std::atan2(-velocity.x,velocity.y):heading;
        float turn=std::remainder(desired-heading,6.28318530718f);
        heading=std::remainder(heading+clamp(turn,-2.3f*dt,2.3f*dt),6.28318530718f);
        // Ease into cruise and brake upright, using actual speed, not stick magnitude.
        const float blend=1-std::exp(-3.8f*dt);
        const float room=clamp((clear-.55f)/2.1f,0,1);
        const float u=clamp(horizontal/22.f,0,1);
        const float cruise=u*u*(3-2*u);
        const float accel=clamp((horizontal-previousForwardSpeed)/std::max(dt,.001f),-26.f,16.f);
        previousForwardSpeed=horizontal;
        const float lean=i.land?0.f:clamp(-1.32f*cruise-.007f*accel+.024f*velocity.z,-1.36f,.15f)*room;
        pitch+=(lean-pitch)*blend;
        // Include lateral command while steering, not just the heading error (which collapses rapidly).
        const float strafe=i.focus&&!i.brake?i.strafe:0;
        const float roll=i.land?0.f:clamp(-turn*.48f-strafe*.20f*cruise,-.43f,.43f)*room;
        bank+=(roll-bank)*(1-std::exp(-4.8f*dt));
        s.delta=next-i.position;s.yaw=heading;s.pitch=pitch;s.bank=bank;
        s.touchdown=i.land&&clear<=.15f&&std::abs(pitch)<.06f&&std::abs(bank)<.06f;
        s.valid=s.delta.finite()&&s.delta.norm()<=1.251f;
        if(!s.valid)brake();
        return s;
    }
};
} // namespace rez85::flight


