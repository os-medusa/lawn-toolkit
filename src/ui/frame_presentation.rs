//! Associate native presentation with the host content authored in this draw.
//! A positive result says nothing about focus, input regions or secure roles.
use gpui::{DisplayId, PresentationSurface, Window};
pub use gpui::{FramePresentationError, FramePresentationOutcome};
use std::future::Future;

/// Register in the root view of the role that owns the submitted surface.
/// The window receipt does not prove visibility of a child, popup or widget. The pin
/// must change when that role's content, configure, output or session changes.
/// Pass an output for an output-specific role. Its positive result requires
/// a matching compositor-reported output; a numeric ID is not an incarnation.
/// The returned future owns the receipt and does not borrow the window.
pub fn track_frame<Pin>(
    window: &mut Window,
    content: Pin,
    output: Option<DisplayId>,
) -> Result<impl Future<Output = FrameObservation<Pin>> + use<Pin>, FramePresentationError> {
    let receipt = window.frame_presentation()?;
    let surface = receipt.surface().clone();
    Ok(async move {
        FrameObservation {
            surface,
            content,
            output,
            outcome: receipt.await,
        }
    })
}

/// A terminal observation, not transferable to a different surface or content.
#[must_use]
pub struct FrameObservation<Pin> {
    surface: PresentationSurface,
    content: Pin,
    output: Option<DisplayId>,
    outcome: FramePresentationOutcome,
}

impl<Pin: Eq> FrameObservation<Pin> {
    /// Call after awaiting, in the current window update that consumes the
    /// result. A replaced window or superseded pin has no applicable outcome.
    pub fn for_current(self, window: &Window, current: &Pin) -> Option<FramePresentationOutcome> {
        self.for_surface(window.presentation_surface(), current)
    }

    fn for_surface(
        self,
        surface: Option<PresentationSurface>,
        current: &Pin,
    ) -> Option<FramePresentationOutcome> {
        if surface.as_ref() != Some(&self.surface) || current != &self.content {
            return None;
        }
        match (self.output, self.outcome) {
            (Some(required), FramePresentationOutcome::Presented { output })
                if output != Some(required) =>
            {
                None
            }
            (_, outcome) => Some(outcome),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::PresentationSurfaceOwner;

    #[test]
    fn only_current_surface_and_current_content_receive_native_outcome() {
        let owner = PresentationSurfaceOwner::new();
        let replacement = PresentationSurfaceOwner::new();
        let revision = 41;
        let observed = |outcome| FrameObservation {
            surface: owner.surface(),
            content: revision,
            output: None,
            outcome,
        };

        use FramePresentationOutcome::{Discarded, Presented};
        for outcome in [Presented { output: None }, Discarded] {
            assert_eq!(
                observed(outcome).for_surface(Some(owner.surface()), &revision),
                Some(outcome)
            );
            assert_eq!(
                observed(outcome).for_surface(Some(owner.surface()), &(revision + 1)),
                None
            );
            assert_eq!(
                observed(outcome).for_surface(Some(replacement.surface()), &revision),
                None
            );
            assert_eq!(observed(outcome).for_surface(None, &revision), None);
        }
    }

    #[test]
    fn output_scoped_frame_needs_observed_output_not_window_placement() {
        use FramePresentationOutcome::{Discarded, Presented};

        let owner = PresentationSurfaceOwner::new();
        let required = DisplayId::new(7);
        let observe = |outcome| {
            FrameObservation {
                surface: owner.surface(),
                content: 1,
                output: Some(required),
                outcome,
            }
            .for_surface(Some(owner.surface()), &1)
        };
        let matching = Presented {
            output: Some(required),
        };
        assert_eq!(observe(matching), Some(matching));
        assert_eq!(
            observe(Presented {
                output: Some(DisplayId::new(8))
            }),
            None
        );
        assert_eq!(observe(Presented { output: None }), None);
        assert_eq!(observe(Discarded), Some(Discarded));
    }
}
