/// An Adapter Identifier
pub struct AdapterId( String );

impl From<String> for AdapterId {
    fn from(s: String) = { AdapterId( s ) }
}

/// A RemoteDevice Identifier
pub struct DeviceId( String );

impl From<String> for DeviceId {
    fn from(s: String) = { DeviceId( s ) }
}
