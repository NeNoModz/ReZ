#pragma once
#include <cmath>

namespace rez85::probe {
struct Vec { double x{}, y{}, z{}; };
inline Vec operator-(Vec a, Vec b) { return {a.x-b.x,a.y-b.y,a.z-b.z}; }
inline double norm(Vec v) { return std::sqrt(v.x*v.x+v.y*v.y+v.z*v.z); }
inline bool finite(Vec v) { return std::isfinite(v.x)&&std::isfinite(v.y)&&std::isfinite(v.z); }
enum class Phase { Ready, Attach, Horizontal, Vertical, Hold, Cleanup, Done };
enum class Command { None, AttachOwnedPed, MoveHorizontal, MoveVertical, DetachAndDeleteOwned };
enum class Result { Pending, Followed, FollowedButFalling, Invalid, TimedOut, LostAttachment, ExcessMotion, HoldDrift, Cancelled };
struct Observation {
    double now{}; // monotonic seconds, not game-time or frame count
    bool safe{}; // adapter verifies story mode, static test area, identity, no player involvement
    bool ownedAlive{}; // both disposable entities still exist and ownership matches
    bool attachedToExpected{}; // native verification of both attachment and parent handle
    bool falling{}; // adapter samples native falling flag at measurement time
    bool cleanupVerified{}; // adapter confirms both original owned entities destroyed
    bool cancel{};
    Vec ped{}, carrier{};
};
class Probe {
    Phase phase_ = Phase::Ready;
    Result result_ = Result::Pending;
    Vec ped0_{}, carrier0_{};
    double started_{}, last_{}, began_{};
    bool measuredFalling_{};
    unsigned holdSamples_{};
    static constexpr double timeout = 1.0;
    static constexpr double distance = 0.5;
    static constexpr double tolerance = 0.12;
    Command stop(Result r) {
        result_=r; phase_=Phase::Cleanup;
        return Command::DetachAndDeleteOwned;
    }
    Command step(Phase next, const Observation& o, Command c) {
        phase_=next; started_=o.now; ped0_=o.ped; carrier0_=o.carrier; return c;
    }
public:
    Phase phase() const { return phase_; }
    Result result() const { return result_; }
    Command tick(const Observation& o) {
        if (phase_==Phase::Done) return Command::None;
        if (phase_==Phase::Cleanup) {
            if (o.cleanupVerified) { phase_=Phase::Done; return Command::None; }
            return Command::DetachAndDeleteOwned; // adapter must be idempotent, never delete by model
        }
        if (o.cancel) return stop(Result::Cancelled);
        if (!o.safe || !o.ownedAlive || !finite(o.ped) || !finite(o.carrier)
            || !std::isfinite(o.now) || (phase_!=Phase::Ready && o.now<last_))
            return stop(Result::Invalid);
        last_=o.now;
        if (phase_==Phase::Ready) {
            if (o.attachedToExpected || norm(o.ped-o.carrier)>2)
                return stop(Result::Invalid);
            began_=o.now;
            return step(Phase::Attach,o,Command::AttachOwnedPed);
        }
        if (o.now-started_>timeout || o.now-began_>4.0) return stop(Result::TimedOut);
        if (phase_==Phase::Attach) {
            if (norm(o.ped-ped0_)>2 || norm(o.carrier-carrier0_)>tolerance)
                return stop(Result::ExcessMotion);
            if (o.attachedToExpected && o.now-started_>=0.10)
                return step(Phase::Horizontal,o,Command::MoveHorizontal);
            return Command::None;
        }
        if (!o.attachedToExpected) return stop(Result::LostAttachment);
        measuredFalling_ = measuredFalling_ || o.falling;
        if (phase_==Phase::Hold) {
            if (norm(o.ped-ped0_)>tolerance || norm(o.carrier-carrier0_)>tolerance)
                return stop(Result::HoldDrift);
            ++holdSamples_;
            if (o.now-started_>=0.40 && holdSamples_>=3)
                return stop(measuredFalling_ ? Result::FollowedButFalling : Result::Followed);
            return Command::None;
        }
        const Vec wanted = phase_==Phase::Horizontal ? Vec{distance,0,0}:Vec{0,0,distance};
        const Vec pd=o.ped-ped0_, cd=o.carrier-carrier0_;
        if (norm(pd)>0.80 || norm(cd)>0.80) return stop(Result::ExcessMotion);
        if (o.now-started_>=0.10 && norm(cd-wanted)<=tolerance && norm(pd-cd)<=tolerance) {
            if (phase_==Phase::Horizontal)
                return step(Phase::Vertical,o,Command::MoveVertical);
            return step(Phase::Hold,o,Command::None);
        }
        return Command::None;
    }
};
} // namespace rez85::probe
