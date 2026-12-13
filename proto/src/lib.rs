//! The contract between the Spider client and the Spider server: `spider.v1`
//! in protobuf, with the tonic client and server stubs generated from it,
//! and what both ends need to keep it.

/// The compiled contract, for the server's reflection service.
pub const FILE_DESCRIPTOR_SET: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/spider.bin"));

pub mod failure;

pub mod spider {
    pub mod v1 {
        tonic::include_proto!("spider.v1");
    }
}
