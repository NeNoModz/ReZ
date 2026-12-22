#include "carrier_probe.h"
#include <cassert>
#include <limits>
#include <iostream>
using namespace rez85::probe;
static Observation start(Probe& p) {
    Observation o{}; o.safe=o.ownedAlive=true; o.ped={0,0,1}; o.carrier={0,0,0};
    assert(p.tick(o)==Command::AttachOwnedPed);
    o.attachedToExpected=true; o.now=.2;
    assert(p.tick(o)==Command::MoveHorizontal);
    return o;
}
static void hold(Probe& p, Observation& o, bool falling=false) {
    assert(p.tick(o)==Command::None && p.phase()==Phase::Hold);
    o.falling=falling;
    o.now=.8; assert(p.tick(o)==Command::None);
    o.now=.9; assert(p.tick(o)==Command::None);
    o.now=1.1; assert(p.tick(o)==Command::DetachAndDeleteOwned);
}
static void cleanup(Probe& p, Observation o, Result r) {
    assert(p.result()==r && p.phase()==Phase::Cleanup);
    assert(p.tick(o)==Command::DetachAndDeleteOwned);
    o.cleanupVerified=true; assert(p.tick(o)==Command::None && p.phase()==Phase::Done);
    assert(p.tick(o)==Command::None);
}
int main() {
    { Probe p; auto o=start(p); o.now=.4; o.carrier.x=o.ped.x=.5;
      assert(p.tick(o)==Command::MoveVertical);
      o.now=.6; o.carrier.z=.5; o.ped.z=1.5;
      hold(p,o); cleanup(p,o,Result::Followed); }
    { Probe p; auto o=start(p); o.now=.4; o.carrier.x=.5;
      assert(p.tick(o)==Command::None); o.now=1.3;
      assert(p.tick(o)==Command::DetachAndDeleteOwned); cleanup(p,o,Result::TimedOut); }
    { Probe p; auto o=start(p); o.now=.4; o.carrier.x=o.ped.x=.5;
      assert(p.tick(o)==Command::MoveVertical); o.now=.6; o.carrier.z=.5;
      assert(p.tick(o)==Command::None); o.now=1.5;
      assert(p.tick(o)==Command::DetachAndDeleteOwned); cleanup(p,o,Result::TimedOut); }
    { Probe p; auto o=start(p); o.attachedToExpected=false;
      assert(p.tick(o)==Command::DetachAndDeleteOwned); cleanup(p,o,Result::LostAttachment); }
    { Probe p; auto o=start(p); o.ped.z=10;
      assert(p.tick(o)==Command::DetachAndDeleteOwned); cleanup(p,o,Result::ExcessMotion); }
    { Probe p; auto o=start(p); o.cancel=true;
      assert(p.tick(o)==Command::DetachAndDeleteOwned); cleanup(p,o,Result::Cancelled); }
    { Probe p; auto o=start(p); o.ped.x=std::numeric_limits<double>::quiet_NaN();
      assert(p.tick(o)==Command::DetachAndDeleteOwned); cleanup(p,o,Result::Invalid); }
    { Probe p; auto o=start(p); o.now=.1;
      assert(p.tick(o)==Command::DetachAndDeleteOwned); cleanup(p,o,Result::Invalid); }
    { Probe p; auto o=start(p); o.ownedAlive=false;
      assert(p.tick(o)==Command::DetachAndDeleteOwned); cleanup(p,o,Result::Invalid); }
    { Probe p; Observation o{}; o.safe=o.ownedAlive=true; o.attachedToExpected=true;
      assert(p.tick(o)==Command::DetachAndDeleteOwned); cleanup(p,o,Result::Invalid); }
    { Probe p; auto o=start(p); o.now=.4; o.carrier.x=o.ped.x=.5; o.falling=true;
      assert(p.tick(o)==Command::MoveVertical); o.now=.6; o.carrier.z=.5; o.ped.z=1.5;
      hold(p,o); cleanup(p,o,Result::FollowedButFalling); }
    { Probe p; auto o=start(p); o.now=.4; o.carrier.x=o.ped.x=.5;
      assert(p.tick(o)==Command::MoveVertical); o.now=.6; o.carrier.z=.5; o.ped.z=1.5;
      hold(p,o,true); cleanup(p,o,Result::FollowedButFalling); }
    { Probe p; auto o=start(p); o.now=.4; o.carrier.x=o.ped.x=.5;
      assert(p.tick(o)==Command::MoveVertical); o.now=.6; o.carrier.z=.5; o.ped.z=1.5;
      assert(p.tick(o)==Command::None && p.phase()==Phase::Hold);
      o.ped.z=1.2; o.now=.8; assert(p.tick(o)==Command::DetachAndDeleteOwned);
      cleanup(p,o,Result::HoldDrift); }
    std::cout << "13 carrier probe scenarios passed\n";
}
