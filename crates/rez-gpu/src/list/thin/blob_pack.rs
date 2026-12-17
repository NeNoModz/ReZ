//! Exact native-word serialization with zero padding only in the partial tail.
pub(super) fn append(words:&mut Vec<u64>, blob:&[u8], packed:bool) {
    if !packed {
        let from=words.len();words.resize(from+blob.len().div_ceil(8),0);
        // SAFETY: newly initialized words cover all bytes, distinct from blob.
        unsafe { std::ptr::copy_nonoverlapping(blob.as_ptr(),words.as_mut_ptr().add(from).cast(),blob.len()); }
        return;
    }
    words.reserve(blob.len().div_ceil(8));
    let mut chunks=blob.chunks_exact(8);
    words.extend(chunks.by_ref().map(|c|u64::from_ne_bytes(c.try_into().expect("eight-byte chunk"))));
    let tail=chunks.remainder();
    if !tail.is_empty() {let mut word=[0u8;8];word[..tail.len()].copy_from_slice(tail);words.push(u64::from_ne_bytes(word));}
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_pack_preserves_headers_payload_native_bytes_and_each_blob_padding() {
        let bytes:Vec<_>=(0..8192).map(|n|((n*37+13)%256)as u8).collect();
        for len in 0..2048 {
            let mut a=vec![0xabcdef,17,93];let mut b=a.clone();
            for data in [&bytes[1..1+len],&bytes[3..3+len%17],&[]] {append(&mut a,data,false);append(&mut b,data,true);}
            assert_eq!(a,b,"length {len}");
        }
    }
}
