//! Advisory output mapping on GPUI's own Wayland connection. The host must
//! independently establish that the D-Bus owner and GPUI connection belong to
//! the same session. Before G1, subscribe to owner/geometry changes and watch
//! for invalidation of `App::wayland_output_revision()` (when available), so
//! a subsequent output change can wake even a failed attempt.
//! Keep this exact observation through G2 and use; never substitute a fresh
//! inventory for an old mapping, even if all names and geometry compare equal.
use gpui::{App, Entity, Render, Task, WaylandOutputSnapshot, Window, WindowHandle, WindowOptions};
pub use gpui::{WaylandOutput, WaylandOutputRevision};
use std::future::Future;

/// A completed inventory, not placement, presentation or input authority.
pub struct OutputInventory(WaylandOutputSnapshot);

impl OutputInventory {
    /// Request a fresh barrier *after* G1. The event loop keeps dispatching;
    /// unavailable or incomplete native inventory is an error, not an empty set.
    pub fn after_geometry_read(cx: &App) -> impl Future<Output = gpui::Result<Self>> + use<> {
        let barrier = cx.wayland_output_barrier();
        async move { barrier.await.map(Self) }
    }

    /// The host can await invalidation and must compare this to GPUI's
    /// current revision when it consumes G2; a live target alone is not enough.
    pub fn revision(&self) -> &WaylandOutputRevision {
        &self.0.revision
    }

    /// Literal v4 names from completed wl_output.done batches. Use
    /// row.target.id() for the host's local resource, never row.display_id.
    /// Some(&[]) is a valid empty set; None means the observation is stale.
    /// A borrowed row is a snapshot, not a lease: after yielding, recheck the
    /// current inventory revision and the independently verified host scope.
    pub fn rows(&self) -> Option<&[WaylandOutput]> {
        self.revision()
            .is_current()
            .then_some(self.0.outputs.as_slice())
    }

    fn target(&self, resource: u64) -> Option<&WaylandOutput> {
        self.rows()?
            .iter()
            .find(|row| row.target.id() == resource && row.target.is_live())
    }

    /// Open on the exact resource selected by the host's qualified mapping.
    /// GPUI rechecks both native identities when the queued open runs. The
    /// host must cancel pending work (or retire an opened role) if its D-Bus
    /// scope or geometry changes; native creation does not authorize input.
    pub fn open_layer_window<V: Render + 'static>(
        &self,
        cx: &mut App,
        resource: u64,
        options: WindowOptions,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
    ) -> Task<gpui::Result<WindowHandle<V>>> {
        let Some(row) = self.target(resource) else {
            return Task::ready(Err(std::io::Error::other(
                "stale or unknown Wayland output resource",
            )
            .into()));
        };
        cx.open_layer_window_on_output(options, row.target.clone(), self.revision().clone(), build)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{DisplayId, WaylandOutputOwner, WaylandOutputRevisionOwner};

    fn output(owner: &WaylandOutputOwner, name: &str, display: u64) -> WaylandOutput {
        WaylandOutput {
            name: name.into(),
            display_id: DisplayId::new(display),
            target: owner.token(),
        }
    }

    #[cfg(feature = "gpui-test-support")]
    #[gpui::test]
    async fn unsupported_platform_is_not_reported_as_an_empty_output_set(
        cx: &mut gpui::TestAppContext,
    ) {
        let pending = cx.read(OutputInventory::after_geometry_read);
        assert!(pending.await.is_err());
    }

    #[test]
    fn identical_name_and_display_are_not_a_resource_identity() {
        let old = WaylandOutputOwner::new();
        let old_revision = WaylandOutputRevisionOwner::new();
        let old_inventory = OutputInventory(WaylandOutputSnapshot {
            revision: old_revision.revision(),
            outputs: vec![output(&old, "DP-1", 7)],
        });
        let old_resource = old.token().id();
        assert!(old_inventory.target(old_resource).is_some());
        drop(old);
        assert!(old_inventory.target(old_resource).is_none());
        drop(old_revision);
        let replacement = WaylandOutputOwner::new();
        let revision = WaylandOutputRevisionOwner::new();
        let inventory = OutputInventory(WaylandOutputSnapshot {
            revision: revision.revision(),
            outputs: vec![output(&replacement, "DP-1", 7)],
        });
        assert!(inventory.target(old_resource).is_none());
        assert_eq!(
            inventory
                .target(replacement.token().id())
                .map(|row| row.display_id),
            Some(DisplayId::new(7)),
        );
    }

    #[test]
    fn retired_inventory_cannot_resolve_even_a_still_live_output() {
        let output_owner = WaylandOutputOwner::new();
        let revision = WaylandOutputRevisionOwner::new();
        let inventory = OutputInventory(WaylandOutputSnapshot {
            revision: revision.revision(),
            outputs: vec![output(&output_owner, "DP-1", 7)],
        });
        let id = output_owner.token().id();
        assert!(inventory.target(id).is_some());
        drop(revision);
        assert!(output_owner.token().is_live());
        assert!(inventory.rows().is_none());
        assert!(inventory.target(id).is_none());
    }
}
