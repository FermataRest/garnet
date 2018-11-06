/// A Host Identifier
#[derive(PartialEq,Eq,Hash)]
pub struct HostId{
    uuid: String
}

impl From<String> for HostId {
    fn from(uuid: String) -> HostId {
        HostId{ uuid } 
    }
}

/// A RemoteDevice Identifier
pub struct DeviceId( String );

impl From<String> for DeviceId {
    fn from(s: String) -> DeviceId {
        DeviceId( s ) 
    }
}

pub mod bt {
    pub enum Error {
        NoAdapter,
        BadResponseFromAdapter
    }

    pub type Result<T> = std::result::Result<T,Error>;
}

#[derive(PartialEq)]
pub enum DiscoveryState {
    Discovering,
    NotDiscovering
}
