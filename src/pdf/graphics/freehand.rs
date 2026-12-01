use super::Vertex;

pub(crate) enum Segment {
    Line(Vertex),
    Cubic(Vertex, Vertex, Vertex),
}

fn lerp(a: Vertex, b: Vertex, t: f32) -> Vertex {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

// Round a sampled corner without moving either endpoint or cutting across a
// long segment. All distances are in the caller's plane (PDF points or DIPs).
fn trim(a: Vertex, b: Vertex, radius: f32) -> Vertex {
    let distance = (b[0] - a[0]).hypot(b[1] - a[1]);
    if distance <= radius * 2. {
        return lerp(a, b, 0.5);
    }
    lerp(a, b, radius / distance)
}

pub(crate) fn segments(
    first: Vertex,
    rest: impl Iterator<Item = Vertex>,
    weight: f32,
    mut emit: impl FnMut(Segment),
) {
    let mut previous = first;
    let mut current = first;
    let mut pen = first;
    for next in rest {
        if next == current {
            continue;
        }
        if previous != current {
            let entry = trim(current, previous, 2. * weight);
            let exit = trim(current, next, 2. * weight);
            if pen != entry {
                emit(Segment::Line(entry));
            }
            // Cubic equivalent of a quadratic whose control point is the sample.
            emit(Segment::Cubic(
                lerp(entry, current, 2. / 3.),
                lerp(exit, current, 2. / 3.),
                exit,
            ));
            pen = exit;
        }
        previous = current;
        current = next;
    }
    if pen != current {
        emit(Segment::Line(current));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_corners_stay_local_and_duplicate_samples_do_not_break_endpoints() {
        let mut result = Vec::new();
        segments(
            [0., 0.],
            [[50., 0.], [50., 0.], [50., 50.]].into_iter(),
            1.,
            |s| result.push(s),
        );
        assert!(matches!(
            result.as_slice(),
            [
                Segment::Line([48., 0.]),
                Segment::Cubic(_, _, [50., 2.]),
                Segment::Line([50., 50.])
            ]
        ));
    }
}
