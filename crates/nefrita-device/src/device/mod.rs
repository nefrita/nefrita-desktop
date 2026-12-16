mod custom_pin_server;
#[cfg(feature = "debug-methods")]
mod debug_methods;
#[cfg(test)]
pub(crate) mod scripted;
mod unlock;
mod version_information;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::connection::DeviceConnection;
use crate::error::DeviceError;
use crate::protocol::{self, MessageReader};

pub use custom_pin_server::{CustomPinServer, CustomPinServerCheckError};
#[cfg(feature = "debug-methods")]
pub use debug_methods::DebugWalletKind;
pub use unlock::UnlockOutcome;
pub use version_information::{AllowedNetworks, DeviceState, VersionInformation};

pub struct Device<Connection> {
    connection: Connection,
    message_reader: MessageReader,
    last_request_number: u32,
}

impl<Connection: DeviceConnection> Device<Connection> {
    pub fn new(connection: Connection) -> Self {
        Self {
            connection,
            message_reader: MessageReader::default(),
            last_request_number: 0,
        }
    }

    pub fn run_without_reply_timeout<DeviceUseOutcome>(
        &mut self,
        use_device: impl FnOnce(&mut Self) -> Result<DeviceUseOutcome, DeviceError>,
    ) -> Result<DeviceUseOutcome, DeviceError> {
        let normal_reply_timeout = self
            .connection
            .reply_timeout()
            .map_err(DeviceError::ConnectionFailed)?;
        self.connection
            .set_reply_timeout(None)
            .map_err(DeviceError::ConnectionFailed)?;
        let device_use_attempt = use_device(self);
        let reply_timeout_restoration = self.connection.set_reply_timeout(normal_reply_timeout);
        let device_use_outcome = device_use_attempt?;
        reply_timeout_restoration.map_err(DeviceError::ConnectionFailed)?;
        Ok(device_use_outcome)
    }

    fn send_request<Parameters: Serialize, MethodResult: DeserializeOwned>(
        &mut self,
        method_name: &str,
        parameters: Option<&Parameters>,
    ) -> Result<MethodResult, DeviceError> {
        let request_identifier = self.write_request(method_name, parameters)?;
        self.message_reader
            .read_reply(&mut self.connection, &request_identifier)
    }

    fn send_request_requiring_confirmation<Parameters: Serialize>(
        &mut self,
        method_name: &str,
        parameters: Option<&Parameters>,
    ) -> Result<(), DeviceError> {
        let device_confirmed: bool = self.send_request(method_name, parameters)?;
        if device_confirmed {
            Ok(())
        } else {
            Err(DeviceError::RequestNotConfirmed {
                method_name: method_name.to_owned(),
            })
        }
    }

    fn write_request<Parameters: Serialize>(
        &mut self,
        method_name: &str,
        parameters: Option<&Parameters>,
    ) -> Result<String, DeviceError> {
        let request_identifier = self.next_request_identifier();
        let encoded_request =
            protocol::encode_request(&request_identifier, method_name, parameters)?;
        self.connection
            .write_all(&encoded_request)
            .and_then(|()| self.connection.flush())
            .map_err(DeviceError::ConnectionFailed)?;
        Ok(request_identifier)
    }

    fn next_request_identifier(&mut self) -> String {
        self.last_request_number = self.last_request_number.wrapping_add(1);
        self.last_request_number.to_string()
    }
}

#[cfg(test)]
impl<Connection> Device<Connection> {
    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }
}

#[cfg(test)]
mod tests;
