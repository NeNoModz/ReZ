//! Opt-in counts of acceleration-structure commands recorded by the title's builder.
//! GPU addresses and descriptor fields say nothing about the bytes behind those addresses.
use super::*;

pub(crate) fn enabled() -> bool {
    crate::genesis_v::enabled(crate::genesis_v::RT_BUILD_STATS)
}

pub(super) struct Destination {
    pub(super) generation: u64,
    /// The previously mapped structure at the same GPU address in the same resource.
    pub(super) previous: Option<u64>,
}

#[derive(Default)]
struct Counts {
    batches: u64,
    tlas: u64,
    blas: u64,
    updates: u64,
    same_live_destination: u64,
    same_batch_address: u64,
    same_batch_input_descriptors: u64,
}

static COUNTS: Mutex<Counts> = Mutex::new(Counts {
    batches: 0,
    tlas: 0,
    blas: 0,
    updates: 0,
    same_live_destination: 0,
    same_batch_address: 0,
    same_batch_input_descriptors: 0,
});

type Build = (
    D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC,
    usize,
    Option<u32>,
);

/// Count only commands that reached D3D12. Scope descriptor comparisons to a
/// single recording call, with no state or raw descriptor pointers retained across calls.
pub(super) fn record(destinations: &[Destination], builds: &[Build], jobs: &[Job]) {
    debug_assert_eq!(destinations.len(), builds.len());
    let mut batch = Counts {
        batches: 1,
        ..Counts::default()
    };
    let mut last_by_address = HashMap::<u64, usize>::new();
    for (i, (destination, (build, job, _))) in destinations.iter().zip(builds).enumerate() {
        let address = build.DestAccelerationStructureData;
        let top = jobs[*job].top;
        batch.tlas += u64::from(top);
        batch.blas += u64::from(!top);
        batch.updates += u64::from(build.Inputs.Flags.0 as u32 & PERFORM_UPDATE != 0);
        batch.same_live_destination += u64::from(destination.previous.is_some());
        if let Some(previous) = last_by_address.insert(address, i) {
            batch.same_batch_address += 1;
            let (earlier_build, earlier_job, _) = &builds[previous];
            if destination.previous == Some(destinations[previous].generation)
                && equal_inputs(
                    build,
                    &jobs[*job].geometries,
                    earlier_build,
                    &jobs[*earlier_job].geometries,
                )
            {
                batch.same_batch_input_descriptors += 1;
            }
        }
    }

    let mut totals = COUNTS.lock().unwrap_or_else(|e| e.into_inner());
    totals.batches += batch.batches;
    totals.tlas += batch.tlas;
    totals.blas += batch.blas;
    totals.updates += batch.updates;
    totals.same_live_destination += batch.same_live_destination;
    totals.same_batch_address += batch.same_batch_address;
    totals.same_batch_input_descriptors += batch.same_batch_input_descriptors;
}

/// Compare the actual D3D12 input fields. BLAS geometry descriptors are
/// compared by value, including their GPU addresses. Nonempty TLAS builds that
/// translated into distinct temporary instance buffers will have distinct input descriptors.
fn equal_inputs(
    left: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC,
    left_geometries: &[D3D12_RAYTRACING_GEOMETRY_DESC],
    right: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC,
    right_geometries: &[D3D12_RAYTRACING_GEOMETRY_DESC],
) -> bool {
    let a = &left.Inputs;
    let b = &right.Inputs;
    if a.Type != b.Type
        || a.Flags != b.Flags
        || a.NumDescs != b.NumDescs
        || a.DescsLayout != b.DescsLayout
        || left.SourceAccelerationStructureData != right.SourceAccelerationStructureData
    {
        return false;
    }
    if a.Type == D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL {
        // SAFETY: host_inputs selects InstanceDescs for top levels.
        return unsafe { a.Anonymous.InstanceDescs == b.Anonymous.InstanceDescs };
    }
    left_geometries.len() == right_geometries.len()
        && left_geometries.iter().zip(right_geometries).all(|(a, b)| {
            a.Type == D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES
                && a.Type == b.Type
                && a.Flags == b.Flags
                // SAFETY: both descriptors are triangles.
                && unsafe { a.Anonymous.Triangles == b.Anonymous.Triangles }
        })
}

pub(crate) fn report() {
    if !enabled() {
        return;
    }
    let counts = std::mem::take(&mut *COUNTS.lock().unwrap_or_else(|e| e.into_inner()));
    tracing::info!(
        "Genesis V RT build stats batches={} TLAS={} BLAS={} updates={} same_live_destination={} same_batch_address={} same_batch_input_descriptors={}",
        counts.batches,
        counts.tlas,
        counts.blas,
        counts.updates,
        counts.same_live_destination,
        counts.same_batch_address,
        counts.same_batch_input_descriptors,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blas_metadata_compares_fields_and_gpu_addresses() {
        let triangle = D3D12_RAYTRACING_GEOMETRY_DESC {
            Type: D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES,
            ..Default::default()
        };
        let a = [triangle];
        let mut b = [triangle];
        let build_a = BuildDesc {
            Inputs: host_inputs(false, 0, 1, &a, 0),
            ..Default::default()
        };
        let mut build_b = BuildDesc {
            Inputs: host_inputs(false, 0, 1, &b, 0),
            ..Default::default()
        };
        assert!(equal_inputs(&build_a, &a, &build_b, &b));

        b[0].Anonymous.Triangles.VertexBuffer.StartAddress = 0x1000;
        assert!(!equal_inputs(&build_a, &a, &build_b, &b));
        b[0] = triangle;
        b[0].Flags = D3D12_RAYTRACING_GEOMETRY_FLAG_OPAQUE;
        assert!(!equal_inputs(&build_a, &a, &build_b, &b));
        b[0] = triangle;
        build_b.Inputs.Flags = D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_ALLOW_UPDATE;
        assert!(!equal_inputs(&build_a, &a, &build_b, &b));
    }

    #[test]
    fn tlas_metadata_compares_instance_address_and_count() {
        let build = |count, address| BuildDesc {
            Inputs: host_inputs(true, 0, count, &[], address),
            ..Default::default()
        };
        let a = build(7, 0x1000);
        assert!(equal_inputs(&a, &[], &build(7, 0x1000), &[]));
        assert!(!equal_inputs(&a, &[], &build(7, 0x2000), &[]));
        assert!(!equal_inputs(&a, &[], &build(8, 0x1000), &[]));
    }

    type BuildDesc = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC;
}
