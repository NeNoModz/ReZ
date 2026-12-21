"""Offline LLVM AMDGPU probe for a generic constant-select comparison.
Not the Windows D3D12 driver. No game data used.
"""
import ctypes as C
from pathlib import Path
L=C.CDLL("libLLVM-19.so")
P=C.c_void_p; I=C.c_int; S=C.c_char_p
def bind(n,r,*a):
 f=getattr(L,n);f.restype=r;f.argtypes=a;return f
for suffix in ["TargetInfo","Target","TargetMC","AsmPrinter"]:
 bind("LLVMInitializeAMDGPU"+suffix,None)()
context=bind("LLVMContextCreate",P)()
mem=bind("LLVMCreateMemoryBufferWithMemoryRangeCopy",P,S,C.c_size_t,S)
parse=bind("LLVMParseIRInContext",I,P,P,C.POINTER(P),C.POINTER(S))
targetfn=bind("LLVMGetTargetFromTriple",I,S,C.POINTER(P),C.POINTER(S))
machine=bind("LLVMCreateTargetMachine",P,P,S,S,S,I,I,I)
emit=bind("LLVMTargetMachineEmitToMemoryBuffer",I,P,P,I,C.POINTER(S),C.POINTER(P))
start=bind("LLVMGetBufferStart",P,P)
size=bind("LLVMGetBufferSize",C.c_size_t,P)
opts=bind("LLVMCreatePassBuilderOptions",P)()
run=bind("LLVMRunPasses",P,P,S,P,P)
t=P(); err=S(); triple=b"amdgcn-amd-amdhsa"
assert targetfn(triple,C.byref(t),C.byref(err))==0
tm=machine(t,triple,b"gfx1101",b"",3,0,0)
assert tm

for name,code in [
("baseline", """%value = bitcast i32 %x to float
 %product = fmul float %value, 2.550000e+02
 %zero = fcmp oeq float %value, 0.0
 %guarded = select i1 %zero, float 0.0, float %product
 %out = fptoui float %guarded to i32"""),
("candidate", """%value = bitcast i32 %x to float
 %product = fmul float %value, 2.550000e+02
 %out = fptoui float %product to i32""")]:
 ir=f'''target triple = "amdgcn-amd-amdhsa"
declare i32 @llvm.amdgcn.workitem.id.x()
define amdgpu_kernel void @probe(ptr addrspace(1) %src, ptr addrspace(1) %dst) {{
entry:
 %lane = call i32 @llvm.amdgcn.workitem.id.x()
 %in = getelementptr i32, ptr addrspace(1) %src, i32 %lane
 %output = getelementptr i32, ptr addrspace(1) %dst, i32 %lane
 %x = load i32, ptr addrspace(1) %in
 {code}
 store i32 %out, ptr addrspace(1) %output
 ret void
}}
'''.encode()
 m=P(); e=S();assert parse(context,mem(ir,len(ir),b"probe"),C.byref(m),C.byref(e))==0,e.value
 assert not run(m,b"default<O3>",tm,opts)
 out=P();assert emit(tm,m,0,C.byref(e),C.byref(out))==0,e.value
 asm=C.string_at(start(out),size(out)).decode()
 Path(__file__).with_name(name+".gfx1101.s").write_text(asm)
 print(name, [l.strip() for l in asm.splitlines() if l.startswith("\t") and not l.strip().startswith(".")][:40])
