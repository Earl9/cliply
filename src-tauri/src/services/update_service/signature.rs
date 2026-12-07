use base64::{engine::general_purpose::STANDARD, Engine as _};
use minisign_verify::{PublicKey, Signature};
use std::io::{Read, Seek, SeekFrom};

pub(super) struct PublisherSignature {
    key: PublicKey,
    signature: Signature,
}

impl PublisherSignature {
    pub(super) fn trusted(signature: &str) -> Result<Self, String> {
        // 更新公钥编译进原生程序，不能从远端清单替换。
        let key = include_str!("../../../update-public-key.txt").trim();
        Self::parse(key, signature)
    }

    pub(super) fn parse(key: &str, signature: &str) -> Result<Self, String> {
        if signature.trim().is_empty() {
            return Err("更新包缺少发布者签名，已停止自动安装。旧版无签名清单不受支持。".into());
        }
        let decode = |value: &str| {
            STANDARD
                .decode(value.trim())
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
        };
        let key = decode(key)
            .and_then(|text| PublicKey::decode(&text).ok())
            .ok_or("应用内更新公钥无效")?;
        let signature = decode(signature)
            .and_then(|text| Signature::decode(&text).ok())
            .ok_or("更新包发布者签名格式无效，已停止自动安装")?;
        // Modern Tauri signer uses prehashed Minisign. No legacy/hash-only fallback.
        key.verify_stream(&signature)
            .map_err(|_| "更新包发布者签名不受信任")?;
        Ok(Self { key, signature })
    }

    pub(super) fn verify(&self, file: &mut (impl Read + Seek)) -> Result<(), String> {
        file.seek(SeekFrom::Start(0))
            .map_err(|_| "无法读取已下载的更新包")?;
        let mut verifier = self
            .key
            .verify_stream(&self.signature)
            .map_err(|_| "更新包发布者签名不受信任")?;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let count = file
                .read(&mut buffer)
                .map_err(|_| "无法读取已下载的更新包")?;
            if count == 0 {
                break;
            }
            verifier.update(&buffer[..count]);
        }
        verifier
            .finalize()
            .map_err(|_| "更新包发布者签名验证失败，已停止自动安装".into())
    }
}
