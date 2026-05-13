use std::env;

#[derive(Debug, Clone, Default)]
pub struct WifiConfigs {
    pub primary: Option<WifiConfig>,
    pub secondary: Option<WifiConfig>,
    pub is_default_config: bool,
}

#[derive(Debug, Clone)]
pub struct WifiConfig {
    pub ssid: String,
    pub password: String,
}

impl WifiConfigs {
    pub fn from_env() -> Self {
        let wifi1 = env::var("wifi1").ok().filter(|s| !s.is_empty());
        let password1 = env::var("password1").ok().filter(|s| !s.is_empty());
        let wifi2 = env::var("wifi2").ok().filter(|s| !s.is_empty());
        let password2 = env::var("password2").ok().filter(|s| !s.is_empty());

        let is_default_config = Self::is_default_configuration(&wifi1, &password1, &wifi2, &password2);

        let primary = wifi1.map(|ssid| WifiConfig {
            ssid: ssid.clone(),
            password: password1.unwrap_or_default(),
        });

        let secondary = wifi2.map(|ssid| WifiConfig {
            ssid: ssid.clone(),
            password: password2.unwrap_or_default(),
        });

        Self { primary, secondary, is_default_config }
    }

    fn is_default_configuration(
        wifi1: &Option<String>,
        password1: &Option<String>,
        wifi2: &Option<String>,
        password2: &Option<String>,
    ) -> bool {
        let is_default_wifi1 = wifi1.as_ref().is_some_and(|w| w == "test1");
        let is_default_password1 = password1.as_ref().is_some_and(|p| p == "test1");
        let is_default_wifi2 = wifi2.as_ref().is_some_and(|w| w == "test2");
        let is_default_password2 = password2.as_ref().is_some_and(|p| p == "test2");

        is_default_wifi1 && is_default_password1 && is_default_wifi2 && is_default_password2
    }

    pub fn is_empty(&self) -> bool {
        self.primary.is_none() && self.secondary.is_none()
    }

    pub fn has_primary(&self) -> bool {
        self.primary.is_some()
    }

    pub fn has_secondary(&self) -> bool {
        self.secondary.is_some()
    }

    pub fn is_default(&self) -> bool {
        self.is_default_config
    }

    pub fn as_slice(&self) -> Vec<&WifiConfig> {
        let mut configs = Vec::new();
        if let Some(ref primary) = self.primary {
            configs.push(primary);
        }
        if let Some(ref secondary) = self.secondary {
            configs.push(secondary);
        }
        configs
    }

    pub fn get_password(&self, ssid: &str) -> Option<&str> {
        if let Some(ref primary) = self.primary {
            if primary.ssid == ssid {
                return Some(&primary.password);
            }
        }
        if let Some(ref secondary) = self.secondary {
            if secondary.ssid == ssid {
                return Some(&secondary.password);
            }
        }
        None
    }
}
