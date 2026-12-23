// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Native Rust types keep their D-Bus wire signatures. Use Option for the
//! upstream invalid Variant; no invented sentinel is ever sent on the bus.
use std::collections::BTreeMap;
pub use zbus::zvariant::{
    Array, Dict, DynamicDeserialize, DynamicType, ObjectPath, OwnedObjectPath,
    OwnedValue as Variant, Signature, Structure, StructureBuilder, Type, Value,
};
pub type VariantMap = BTreeMap<String, Variant>;
pub fn signature_of<T: Type>() -> &'static Signature {
    T::SIGNATURE
}
/// The individual arguments even when their number or signatures are not known
/// until runtime. The body is decoded by zvariant, including attached fds.
pub fn arguments(message: &zbus::Message) -> zbus::Result<Vec<Variant>> {
    let body = message.body();
    if body.is_empty() {
        return Ok(vec![]);
    }
    let values: Structure<'_> = body.deserialize()?;
    values
        .into_fields()
        .into_iter()
        .map(|v| v.try_to_owned().map_err(Into::into))
        .collect()
}
/// Pushes a value under its *own* signature. Use Value::new(value) instead of
/// Value::from(value) to explicitly nest an already-dynamic value inside “v”.
pub fn argument_structure<'a>(
    fields: impl IntoIterator<Item = Value<'a>>,
) -> zbus::zvariant::Result<Structure<'a>> {
    let mut builder = StructureBuilder::new();
    for field in fields {
        builder.push_value(field)
    }
    builder.build()
}

#[cfg(unix)]
mod unix {
    use std::{
        io,
        os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd, RawFd},
        sync::Arc,
    };
    /// Copies share ownership; release() returns a separately owned descriptor
    /// while the original remains valid, as in Cutefish UnixFd.
    #[derive(Clone, Debug, Default)]
    pub struct UnixFd(Option<Arc<OwnedFd>>);
    impl UnixFd {
        pub fn adopt(fd: OwnedFd) -> Self {
            Self(Some(Arc::new(fd)))
        }
        pub fn duplicate(fd: BorrowedFd<'_>) -> io::Result<Self> {
            fd.try_clone_to_owned().map(Self::adopt)
        }
        pub fn fd(&self) -> RawFd {
            self.0.as_ref().map_or(-1, |fd| fd.as_raw_fd())
        }
        pub fn is_valid(&self) -> bool {
            self.0.is_some()
        }
        pub fn release(&self) -> io::Result<OwnedFd> {
            self.0
                .as_ref()
                .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?
                .try_clone()
        }
        pub fn as_value(&self) -> Option<zbus::zvariant::Fd<'_>> {
            Some(zbus::zvariant::Fd::from(self.0.as_ref()?.as_fd()))
        }
    }
    impl PartialEq for UnixFd {
        fn eq(&self, r: &Self) -> bool {
            self.fd() == r.fd()
        }
    }
    impl Eq for UnixFd {}
}
#[cfg(unix)]
pub use unix::UnixFd;
/// Reads one argument under its own signature; no coercion on a mismatch.
pub fn argument<T: TryFrom<Variant>>(
    message: &zbus::Message,
    index: usize,
) -> zbus::Result<Option<T>> {
    Ok(arguments(message)?
        .into_iter()
        .nth(index)
        .and_then(|v| T::try_from(v).ok()))
}

/// Mirrors Message::read's leading-argument behavior: well-typed extra
/// trailing arguments do not invalidate a successful read.
pub trait FromArguments: Sized {
    fn from_arguments(args: &[Variant]) -> Option<Self>;
}
impl FromArguments for () {
    fn from_arguments(_: &[Variant]) -> Option<Self> {
        Some(())
    }
}
macro_rules! tuple_args {
    ($($t:ident),+) => {impl<$($t:TryFrom<Variant>),+> FromArguments for ($($t,)+){
        fn from_arguments(args:&[Variant])->Option<Self>{let mut it=args.iter();Some(($($t::try_from(it.next()?.try_clone().ok()?).ok()?,)+))}
    }};
}
tuple_args!(A);
tuple_args!(A, B);
tuple_args!(A, B, C);
tuple_args!(A, B, C, D);
tuple_args!(A, B, C, D, E);
tuple_args!(A, B, C, D, E, F);
tuple_args!(A, B, C, D, E, F, G);
tuple_args!(A, B, C, D, E, F, G, H);
tuple_args!(A, B, C, D, E, F, G, H, I);
tuple_args!(A, B, C, D, E, F, G, H, I, J);
tuple_args!(A, B, C, D, E, F, G, H, I, J, K);
tuple_args!(A, B, C, D, E, F, G, H, I, J, K, L);
pub fn read_arguments<T: FromArguments>(message: &zbus::Message) -> zbus::Result<Option<T>> {
    Ok(T::from_arguments(&arguments(message)?))
}
