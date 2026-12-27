//! Cutting a snapshot into the size a calendar property holds, and joining it again.

use vstd::prelude::*;

verus! {

/// The longest property value that Google Calendar stores whole. It cuts the rest silently.
pub const CHUNK_BYTES: usize = 1024;

pub open spec fn joined(chunks: Seq<Vec<u8>>) -> Seq<u8>
    decreases chunks.len(),
{
    if chunks.len() == 0 {
        Seq::empty()
    } else {
        joined(chunks.drop_last()) + chunks.last()@
    }
}

pub fn split(bytes: &[u8]) -> (chunks: Vec<Vec<u8>>)
    ensures
        joined(chunks@) == bytes@,
        forall|i: int| 0 <= i < chunks.len() ==> (#[trigger] chunks[i]).len() <= CHUNK_BYTES,
{
    let mut chunks: Vec<Vec<u8>> = Vec::new();
    let mut start: usize = 0;
    while start < bytes.len()
        invariant
            start <= bytes.len(),
            joined(chunks@) == bytes@.subrange(0, start as int),
            forall|i: int| 0 <= i < chunks.len() ==> (#[trigger] chunks[i]).len() <= CHUNK_BYTES,
        decreases bytes.len() - start,
    {
        let end = if bytes.len() - start > CHUNK_BYTES {
            start + CHUNK_BYTES
        } else {
            bytes.len()
        };
        let mut chunk: Vec<u8> = Vec::new();
        let mut i = start;
        while i < end
            invariant
                start <= i <= end <= bytes.len(),
                chunk@ == bytes@.subrange(start as int, i as int),
            decreases end - i,
        {
            chunk.push(bytes[i]);
            i += 1;
            assert(chunk@ == bytes@.subrange(start as int, i as int));
        }
        let ghost before = chunks@;
        chunks.push(chunk);
        proof {
            assert(chunks@.drop_last() == before);
            assert(bytes@.subrange(0, start as int) + bytes@.subrange(start as int, end as int)
                == bytes@.subrange(0, end as int));
        }
        start = end;
    }
    assert(bytes@.subrange(0, start as int) == bytes@);
    chunks
}

pub fn join(chunks: &[Vec<u8>]) -> (bytes: Vec<u8>)
    ensures
        bytes@ == joined(chunks@),
{
    let mut bytes: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < chunks.len()
        invariant
            i <= chunks.len(),
            bytes@ == joined(chunks@.subrange(0, i as int)),
        decreases chunks.len() - i,
    {
        let ghost before = bytes@;
        let chunk = &chunks[i];
        let mut j = 0;
        while j < chunk.len()
            invariant
                j <= chunk.len(),
                bytes@ == before + chunk@.subrange(0, j as int),
            decreases chunk.len() - j,
        {
            bytes.push(chunk[j]);
            j += 1;
            assert(bytes@ == before + chunk@.subrange(0, j as int));
        }
        proof {
            assert(chunk@.subrange(0, j as int) == chunk@);
            assert(chunks@.subrange(0, i + 1).drop_last() == chunks@.subrange(0, i as int));
        }
        i += 1;
    }
    assert(chunks@.subrange(0, i as int) == chunks@);
    bytes
}

} // verus!
