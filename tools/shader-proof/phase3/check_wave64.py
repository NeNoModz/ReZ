"""Model exact logical-group vote equivalence under arbitrary physical wave mappings."""
import itertools,random
rng=random.Random(0x52455a)
def test(layout, width, group_width, votes, active=None):
    n=len(votes)
    logical=list(range(0,n,group_width))
    wave_of={t:wave for wave in layout for t in wave}
    assert sorted(wave_of)==list(range(n))
    active=set(range(n)) if active is None else active
    # The real shader has all lanes active at initialization.
    def rep_ok(t):
        wave=wave_of[t]
        live=[u for u in wave if u in active]
        return width==group_width and len(live)==group_width and all(u//group_width==t//group_width for u in live)
    ok=all(rep_ok(t) for t in logical)
    expected=[any(votes[u] for u in range(k,k+group_width)) for k in logical]
    if ok:
        for t in range(n):
            assert set(wave_of[t])==set(range((t//group_width)*group_width,(t//group_width+1)*group_width))
            assert any(votes[u] for u in wave_of[t])==expected[t//group_width]
    else:
        # Original shared-word fallback receives precisely the positive logical votes.
        flags=[False]*len(logical)
        for t,v in enumerate(votes):
            if v:flags[t//group_width]=True
        assert flags==expected
    return ok

small=0
# Small analog: all 8! permutations, with 4 groups of 2; vary predicates.
for p in itertools.permutations(range(8)):
    layout=[p[i:i+2] for i in range(0,8,2)]
    for mask in (0,255,0x55,0xaa,1,128,0x36):
        test(layout,2,2,[bool(mask>>j&1) for j in range(8)])
        small+=1
counts=[0,0]
for i in range(25000):
    width=64 if i%4 else 32
    ids=list(range(256))
    if i%5==0:
        waves=[ids[j:j+width] for j in range(0,256,width)]
        for wave in waves:rng.shuffle(wave)
        rng.shuffle(waves)
    elif i%5==1:
        # Mix just a pair of nonrepresentative threads.
        ids[1],ids[65]=ids[65],ids[1]
        waves=[ids[j:j+width] for j in range(0,256,width)]
    else:
        rng.shuffle(ids)
        waves=[ids[j:j+width] for j in range(0,256,width)]
    for _ in range(2):
        live=[rng.random()<rng.random() for _ in ids]
        vcc=[rng.getrandbits(1) for _ in ids]
        counts[test(waves,width,64,[a and b for a,b in zip(live,vcc)])]+=1
print(f"{small} exhaustive small-layout vote tests and {sum(counts)} full-size exchanges; {counts[1]} fast, {counts[0]} fallback; exact")
