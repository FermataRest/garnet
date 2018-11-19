/// A Host Identifier
pub struct HostId( String );

impl From<String> for HostId {
    fn from(s: String) = { HostId( s ) }
}

/// A RemoteDevice Identifier
pub struct DeviceId( String );

impl From<String> for DeviceId {
    fn from(s: String) = { DeviceId( s ) }
}
