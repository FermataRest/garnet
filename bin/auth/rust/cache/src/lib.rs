// Copyright 2018 The Fuchsia Authors. All rights reserved.
// Use of this source code is governed by a BSD-style license that can be
// found in the LICENSE file.

//! AuthCache manages an in-memory cache of recently used short-lived authentication tokens.
#![deny(warnings)]
#![deny(missing_docs)]

use std::str::FromStr;
use failure::{format_err, Error, Fail};
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// Constant offset for the cache expiry. Tokens will only be returned from
/// the cache if they have at least this much life remaining.
const PADDING_FOR_TOKEN_EXPIRY: Duration = Duration::from_secs(600);

/// An enumeration of the possile failure modes for operations on a `TokenCache`.
#[derive(Debug, PartialEq, Eq, Fail)]
pub enum AuthCacheError {
    /// One or more inputs were not valid.
    #[fail(display = "invalid argument")]
    InvalidArguments,
    /// The supplied key could not be found in the cache.
    #[fail(display = "supplied key not found in cache")]
    KeyNotFound,
}

/// Representation of a single OAuth token including its expiry time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OAuthToken {
    expiry_time: SystemTime,
    token: String,
}

impl OAuthToken {
    /// Gets the `SystemTime` at which the token will no longer be valid.
    pub fn expiry_time(&self) -> &SystemTime {
        &self.expiry_time
    }
}

impl Deref for OAuthToken {
    type Target = str;

    fn deref(&self) -> &str {
        &*self.token
    }
}

impl From<fidl_fuchsia_auth::AuthToken> for OAuthToken {
    fn from(auth_token: fidl_fuchsia_auth::AuthToken) -> OAuthToken {
        OAuthToken {
            expiry_time: SystemTime::now() + Duration::from_secs(auth_token.expires_in),
            token: auth_token.token,
        }
    }
}

/// Representation of a single Firebase token including its expiry time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirebaseAuthToken {
    id_token: String,
    local_id: Option<String>,
    email: Option<String>,
    expiry_time: SystemTime,
}

impl From<fidl_fuchsia_auth::FirebaseToken> for FirebaseAuthToken {
    fn from(firebase_token: fidl_fuchsia_auth::FirebaseToken) -> FirebaseAuthToken {
        FirebaseAuthToken {
            id_token: firebase_token.id_token,
            local_id: firebase_token.local_id,
            email: firebase_token.email,
            expiry_time: SystemTime::now() + Duration::from_secs(firebase_token.expires_in),
        }
    }
}

impl FirebaseAuthToken {
    /// Returns a new FIDL `FirebaseToken` using data cloned from our
    /// internal representation.
    pub fn to_fidl(&self) -> fidl_fuchsia_auth::FirebaseToken {
        fidl_fuchsia_auth::FirebaseToken {
            id_token: self.id_token.clone(),
            local_id: self.local_id.clone(),
            email: self.email.clone(),
            expires_in: match self.expiry_time.duration_since(SystemTime::now()) {
                Ok(duration) => duration.as_secs(),
                Err(_) => 0,
            },
        }
    }
}

#[derive(Clone, Hash, Debug, PartialEq, Eq)]
struct FirebaseCacheKey {
    idp_provider: String,
    idp_credential_id: String,
    fb_api_key: String
}
#[derive(Clone, Hash, Debug, PartialEq, Eq)]
struct IdCacheKey {
    idp_provider: String,
    idp_credential_id: String,
    audience: String
}
#[derive(Clone, Hash, Debug, PartialEq, Eq)]
struct AccessCacheKey {
    idp_provider: String,
    idp_credential_id: String,
    scopes: Vec<String>
}
#[derive(Clone, Hash, Debug, PartialEq, Eq)]
enum CacheKey {
    Firebase(FirebaseCacheKey),
    Id(IdCacheKey),
    Access(AccessCacheKey)
}

impl CacheKey {
    /// Create a new `CacheKey`, or returns `Error` if any input is empty.
    pub fn new_firebase_key(idp_provider: String, idp_credential_id: String, fb_api_key: String) -> Result<CacheKey, Error> {
        if idp_provider.is_empty() {
            Err(format_err!("idp_provider cannot be empty"))
        } else if idp_credential_id.is_empty() {
            Err(format_err!("idp_credential_id cannot be empty"))
        } else if fb_api_key.is_empty() {
            Err(format_err!("idp_credential_id cannot be empty"))
        } else {
            Ok(CacheKey::Firebase(FirebaseCacheKey{
                idp_provider,
                idp_credential_id,
                fb_api_key
            }))
        }
    }

    pub fn new_id_key(idp_provider: String, idp_credential_id: String, audience: String) -> Result<CacheKey, Error> {
        if idp_provider.is_empty() {
            Err(format_err!("idp_provider cannot be empty"))
        } else if idp_credential_id.is_empty() {
            Err(format_err!("idp_credential_id cannot be empty"))
        } else if audience.is_empty() {
            Err(format_err!("audience cannot be empty"))
        } else {
            Ok(CacheKey::Id(IdCacheKey{
                idp_provider,
                idp_credential_id,
                audience
            }))
        }
    }

    pub fn new_access_key(idp_provider: String, idp_credential_id: String, scopes: Vec<String>) -> Result<CacheKey, Error> {
        if idp_provider.is_empty() {
            Err(format_err!("idp_provider cannot be empty"))
        } else if idp_credential_id.is_empty() {
            Err(format_err!("idp_credential_id cannot be empty"))
        } else {
            Ok(CacheKey::Access(AccessCacheKey{
                idp_provider,
                idp_credential_id,
                scopes
            }))
        }
    }

    pub fn as_key_string(&self) -> String {
        match &self {
            CacheKey::Firebase(_key) => { String::from_str("Thing").unwrap() },
            CacheKey::Access(_key) => { String::from_str("Thing").unwrap() },
            CacheKey::Id(_key) => { String::from_str("Thing").unwrap() }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CacheToken {
    Firebase(FirebaseAuthToken),
    Id(OAuthToken),
    Access(OAuthToken)
}

impl CacheToken {
    pub fn expiry_time(&self) -> SystemTime {
        match self {
            CacheToken::Firebase(token) => token.expiry_time,
            CacheToken::Id(token) => token.expiry_time,
            CacheToken::Access(token) => token.expiry_time
        }
    }

    pub fn is_expired(&self) -> bool {
        let current_time = SystemTime::now();
        return self.expiry_time() - PADDING_FOR_TOKEN_EXPIRY > current_time;
    }
}

/// A collection of auth tokens, keyed by their cache keys.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TokenCache {
    /// A map from CacheKeys to CacheTokens.
    map: HashMap<CacheKey, Arc<CacheToken>>
}

impl TokenCache {
    /// Constructs a new, empty, `TokenSet`.
    pub fn new(size: usize) -> TokenCache {
        TokenCache {
            map: HashMap::with_capacity(size),
        }
    }

    /// Returns true if this set contains at least one valid OAuth or Firebase
    /// token.
    fn is_valid(&self) -> bool {
        !self.map.is_empty()
    }

    /// Removes any expired OAuth and Firebase tokens from this set and
    /// returns true if no valid OAuth tokens remain.
    fn remove_expired_tokens(&mut self) -> bool {
        self.map.retain(|_, v| !v.is_expired());
        !self.is_valid()
    }

    pub fn get_token(&mut self, cache_key: &CacheKey) -> Option<Arc<CacheToken>> {

        if let Some(token) = self.map.get(cache_key).map(|t| t.clone()) { 
            self.map.remove(cache_key);
            return Some(token);
        }

        return None;
    }

    /// Adds a token to the token cache, keyed by the provided CacheKey.
    pub fn put_token(&mut self, cache_key: CacheKey, token: Arc<CacheToken>) {
        self.map.insert(cache_key, token);
    }

    /// Removes the token associated with the supplied `cache_key`, returning an error
    /// if it doesn't exist.
    pub fn delete(&mut self, cache_key: &CacheKey) -> Result<(), AuthCacheError> {
        if !self.map.contains_key(cache_key) {
            Err(AuthCacheError::KeyNotFound)
        } else {
            self.map.remove(cache_key);
            Ok(())
        }
    }

    /// Returns true if the supplied `cache_key` is present in this cache.
    /// NOTE that this does not attempt to check if the token has expired or not.
    pub fn has_key(&self, cache_key: &CacheKey) -> bool {
        self.map.contains_key(cache_key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fidl_fuchsia_auth::TokenType;

    const CACHE_SIZE: usize = 3;

    const TEST_IDP: &str = "test.com";
    const TEST_CREDENTIAL_ID: &str = "test.com/profiles/user";
    const TEST_EMAIL: &str = "user@test.com";
    const TEST_AUDIENCE: &str = "test_audience";
    const TEST_SCOPE_A: &str = "test_scope_a";
    const TEST_SCOPE_B: &str = "test_scope_b";
    const TEST_ID_TOKEN: &str = "ID token for test user";
    const TEST_ACCESS_TOKEN: &str = "Access token for test user";
    const TEST_API_KEY: &str = "Test API key";
    const TEST_FIREBASE_ID_TOKEN: &str = "Firebase token for test user";
    const TEST_FIREBASE_LOCAL_ID: &str = "Local ID for test firebase token";
    const LONG_EXPIRY: Duration = Duration::from_secs(3000);
    const ALREADY_EXPIRED: Duration = Duration::from_secs(1);

    fn build_test_cache_key(suffix: &str) -> CacheKey {
        CacheKey::Id {
            idp_provider: TEST_IDP.to_string(),
            idp_credential_id: TEST_CREDENTIAL_ID.to_string() + suffix,
            audience: test_audience
        }
    }

    fn build_test_id_token(time_until_expiry: Duration, suffix: &str) -> Arc<AuthToken> {
        Arc::new(CacheToken::OAuthToken {
            expiry_time: SystemTime::now() + time_until_expiry,
            token: TEST_ID_TOKEN.to_string() + suffix,
            scopes
        })
    }

    fn build_test_access_token(time_until_expiry: Duration, suffix: &str) -> Arc<OAuthToken> {
        Arc::new(OAuthToken {
            expiry_time: SystemTime::now() + time_until_expiry,
            token: TEST_ACCESS_TOKEN.to_string() + suffix,
        })
    }

    fn build_test_firebase_token(
        time_until_expiry: Duration, suffix: &str,
    ) -> Arc<FirebaseAuthToken> {
        Arc::new(FirebaseAuthToken {
            expiry_time: SystemTime::now() + time_until_expiry,
            id_token: TEST_FIREBASE_ID_TOKEN.to_string() + suffix,
            local_id: Some(TEST_FIREBASE_LOCAL_ID.to_string() + suffix),
            email: Some(TEST_EMAIL.to_string()),
        })
    }

    #[test]
    fn test_oauth_from_fidl() {
        let fidl_type = fidl_fuchsia_auth::AuthToken {
            token_type: TokenType::AccessToken,
            expires_in: LONG_EXPIRY.as_secs(),
            token: TEST_ACCESS_TOKEN.to_string(),
        };

        let time_before_conversion = SystemTime::now();
        // Why do we need a native type instead of the codegen'd struct type created by fidl.
        let native_type = OAuthToken::from(fidl_type);
        let time_after_conversion = SystemTime::now();

        // Assert fidl -> rust struct converstion was correct.
        assert_eq!(&native_type.token, TEST_ACCESS_TOKEN);
        // Assert expiration time is correct.
        assert!(native_type.expiry_time >= time_before_conversion + LONG_EXPIRY);
        assert!(native_type.expiry_time <= time_after_conversion + LONG_EXPIRY);

        // Also verify our implementation of the Deref trait
        assert_eq!(&*native_type, TEST_ACCESS_TOKEN);
    }

    #[test]
    fn test_firebase_from_fidl() {
        let fidl_type = fidl_fuchsia_auth::FirebaseToken {
            id_token: TEST_FIREBASE_ID_TOKEN.to_string(),
            local_id: Some(TEST_FIREBASE_LOCAL_ID.to_string()),
            email: Some(TEST_EMAIL.to_string()),
            expires_in: LONG_EXPIRY.as_secs(),
        };

        let time_before_conversion = SystemTime::now();
        let native_type = FirebaseAuthToken::from(fidl_type);
        let time_after_conversion = SystemTime::now();

        assert_eq!(&native_type.id_token, TEST_FIREBASE_ID_TOKEN);
        assert_eq!(
            native_type.local_id,
            Some(TEST_FIREBASE_LOCAL_ID.to_string())
        );
        assert_eq!(native_type.email, Some(TEST_EMAIL.to_string()));
        assert!(native_type.expiry_time >= time_before_conversion + LONG_EXPIRY);
        assert!(native_type.expiry_time <= time_after_conversion + LONG_EXPIRY);
    }

    #[test]
    fn test_firebase_to_fidl() {
        let time_before_conversion = SystemTime::now();
        let native_type = FirebaseAuthToken {
            id_token: TEST_FIREBASE_ID_TOKEN.to_string(),
            local_id: Some(TEST_FIREBASE_LOCAL_ID.to_string()),
            email: Some(TEST_EMAIL.to_string()),
            expiry_time: time_before_conversion + LONG_EXPIRY,
        };

        let fidl_type = native_type.to_fidl();
        let elapsed_time_during_conversion = SystemTime::now()
            .duration_since(time_before_conversion)
            .unwrap();

        assert_eq!(&fidl_type.id_token, TEST_FIREBASE_ID_TOKEN);
        assert_eq!(fidl_type.local_id, Some(TEST_FIREBASE_LOCAL_ID.to_string()));
        assert_eq!(fidl_type.email, Some(TEST_EMAIL.to_string()));
        assert!(fidl_type.expires_in <= LONG_EXPIRY.as_secs());
        assert!(
            fidl_type.expires_in
                >= (LONG_EXPIRY.as_secs() - elapsed_time_during_conversion.as_secs()) - 1
        );
    }

    #[test]
    fn test_get_and_put_id_token() {
        let mut token_cache = TokenCache::new(CACHE_SIZE);

        // Verify requesting an entry from an cache that does not contain it fails.
        let key = build_test_cache_key("");
        assert_eq!(token_cache.get_id_token(&key, TEST_AUDIENCE), None);

        // Verify inserting then retrieving a token succeeds.
        let token_1 = build_test_id_token(LONG_EXPIRY, "1");
        token_cache.put_id_token(key.clone(), TEST_AUDIENCE.to_string(), token_1.clone());
        assert_eq!(
            token_cache.get_id_token(&key, TEST_AUDIENCE),
            Some(token_1.clone())
        );

        // Verify a second token on a different audience can be stored in the key
        // without conflict.
        let audience_2 = "";
        let token_2 = build_test_id_token(LONG_EXPIRY, "2");
        assert_eq!(token_cache.get_id_token(&key, audience_2), None);
        token_cache.put_id_token(key.clone(), audience_2.to_string(), token_2.clone());
        assert_eq!(token_cache.get_id_token(&key, audience_2), Some(token_2));
    }

    #[test]
    fn test_get_and_put_access_token() {
        let mut token_cache = TokenCache::new(CACHE_SIZE);

        // Verify requesting an entry from an cache that does not contain it fails.
        let key = build_test_cache_key("");
        let scopes = vec![TEST_SCOPE_A, TEST_SCOPE_B];
        assert_eq!(token_cache.get_access_token(&key, &scopes), None);

        // Verify inserting then retrieving a token succeeds.
        let token_1 = build_test_access_token(LONG_EXPIRY, "1");
        token_cache.put_access_token(key.clone(), &scopes, token_1.clone());
        assert_eq!(
            token_cache.get_access_token(&key, &scopes),
            Some(token_1.clone())
        );

        // We don't create a canonical ordering of scopes, so can store a different
        // token with the same scopes in reverse order.
        let reversed_scopes = vec![TEST_SCOPE_B, TEST_SCOPE_A];
        let token_2 = build_test_id_token(LONG_EXPIRY, "2");
        token_cache.put_access_token(key.clone(), &reversed_scopes, token_2.clone());
        assert_eq!(
            token_cache.get_access_token(&key, &reversed_scopes),
            Some(token_2)
        );

        // Check that storing with a single scope and an empty scope vector also work.
        let single_scope = vec![TEST_SCOPE_A];
        let token_3 = build_test_id_token(LONG_EXPIRY, "3");
        token_cache.put_access_token(key.clone(), &single_scope, token_3.clone());
        assert_eq!(
            token_cache.get_access_token(&key, &single_scope),
            Some(token_3)
        );
        let no_scopes: Vec<String> = vec![];
        let token_4 = build_test_id_token(LONG_EXPIRY, "4");
        token_cache.put_access_token(key.clone(), &no_scopes, token_4.clone());
        assert_eq!(
            token_cache.get_access_token(&key, &no_scopes),
            Some(token_4)
        );

        // And finally check that we didn't dork up the original entry.
        assert_eq!(
            token_cache.get_access_token(&key, &scopes),
            Some(token_1.clone())
        );
    }

    #[test]
    fn test_has_key() {
        let mut token_cache = TokenCache::new(CACHE_SIZE);
        let key = build_test_cache_key("");
        assert_eq!(token_cache.has_key(&key), false);
        token_cache.put_id_token(
            key.clone(),
            TEST_AUDIENCE.to_string(),
            build_test_id_token(LONG_EXPIRY, ""),
        );
        assert_eq!(token_cache.has_key(&key), true);
    }

    #[test]
    fn test_delete() {
        let mut token_cache = TokenCache::new(CACHE_SIZE);
        let key = build_test_cache_key("");
        assert_eq!(token_cache.delete(&key), Err(AuthCacheError::KeyNotFound));
        token_cache.put_access_token(
            key.clone(),
            &vec![TEST_SCOPE_A],
            build_test_access_token(LONG_EXPIRY, ""),
        );
        assert_eq!(token_cache.has_key(&key), true);
        assert_eq!(token_cache.delete(&key), Ok(()));
        assert_eq!(token_cache.has_key(&key), false);
    }

    #[test]
    fn test_remove_oauth_on_expiry() {
        let mut token_cache = TokenCache::new(CACHE_SIZE);

        // Insert one entry thats already expired and one that hasn't.
        let scopes = vec![TEST_SCOPE_A, TEST_SCOPE_B];
        let key_1 = build_test_cache_key("1");
        let access_token_1 = build_test_access_token(LONG_EXPIRY, "1");
        token_cache.put_access_token(key_1.clone(), &scopes, access_token_1.clone());
        let key_2 = build_test_cache_key("2");
        let access_token_2 = build_test_access_token(ALREADY_EXPIRED, "2");
        token_cache.put_access_token(key_2.clone(), &scopes, access_token_2.clone());

        // Both keys should be present.
        assert_eq!(token_cache.has_key(&key_1), true);
        assert_eq!(token_cache.has_key(&key_2), true);

        // Getting the expired key should fail and remove it from the cache.
        assert_eq!(
            token_cache.get_access_token(&key_1, &scopes),
            Some(access_token_1)
        );
        assert_eq!(token_cache.get_access_token(&key_2, &scopes), None);
        assert_eq!(token_cache.has_key(&key_1), true);
        assert_eq!(token_cache.has_key(&key_2), false);
    }

    #[test]
    fn test_get_and_put_firebase_token() {
        let mut token_cache = TokenCache::new(CACHE_SIZE);

        // Create a new entry in the cache without any firebase tokens.
        let key = build_test_cache_key("1");
        token_cache.put_id_token(
            key.clone(),
            TEST_AUDIENCE.to_string(),
            build_test_access_token(LONG_EXPIRY, ""),
        );
        assert_eq!(token_cache.get_firebase_token(&key, TEST_API_KEY), None);

        // Add a firebase token and verify it can be retreived.
        let firebase_token = build_test_firebase_token(LONG_EXPIRY, "");
        token_cache.put_firebase_token(
            key.clone(),
            TEST_API_KEY.to_string(),
            firebase_token.clone(),
        );
        assert_eq!(
            token_cache.get_firebase_token(&key, TEST_API_KEY),
            Some(firebase_token)
        );
    }

    #[test]
    fn test_remove_firebase_on_expiry() {
        let mut token_cache = TokenCache::new(CACHE_SIZE);

        // Create a new entry in the cache without any firebase tokens.
        let key = build_test_cache_key("1");

        // Add two firebase tokens, one expired, one not.
        let firebase_token_1 = build_test_firebase_token(LONG_EXPIRY, "1");
        let firebase_api_key_1 = TEST_API_KEY.to_string() + "1";
        token_cache.put_firebase_token(
            key.clone(),
            firebase_api_key_1.clone(),
            firebase_token_1.clone(),
        );
        let firebase_token_2 = build_test_firebase_token(ALREADY_EXPIRED, "2");
        let firebase_api_key_2 = TEST_API_KEY.to_string() + "2";
        token_cache.put_firebase_token(
            key.clone(),
            firebase_api_key_2.clone(),
            firebase_token_2.clone(),
        );

        // Verify only the not expired token is accessible.
        assert_eq!(
            token_cache.get_firebase_token(&key, &firebase_api_key_1),
            Some(firebase_token_1)
        );
        assert_eq!(
            token_cache.get_firebase_token(&key, &firebase_api_key_2),
            None
        );
    }
}
