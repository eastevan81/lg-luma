//! Home Assistant entity widgets. One worker keeps a WebSocket to Home Assistant open while a
//! widget or the entity picker needs it: it authenticates with the long-lived token, reads every
//! state once (for the picker) and then receives live changes of the watched entities through
//! `subscribe_entities`. Nothing here runs on the SDL thread; the token never leaves the TV.
use crate::model::HomeAssistantSettings;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    net::{TcpStream, ToSocketAddrs},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tungstenite::{Message, stream::MaybeTlsStream};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Entity {
    pub id: String,
    pub name: String,
    pub state: String,
    pub unit: String,
}

impl Entity {
    fn from_state(value: &Value) -> Option<Self> {
        let id = value["entity_id"].as_str()?.to_owned();
        let attributes = &value["attributes"];
        Some(Self {
            name: attributes["friendly_name"]
                .as_str()
                .unwrap_or(&id)
                .to_owned(),
            state: display_state(&id, value["state"].as_str().unwrap_or(""), attributes),
            unit: attributes["unit_of_measurement"]
                .as_str()
                .unwrap_or("")
                .to_owned(),
            id,
        })
    }
    pub fn domain(&self) -> &str {
        self.id.split('.').next().unwrap_or("")
    }
    /// The value as shown on the widget, with its unit.
    pub fn value(&self) -> String {
        if self.unit.is_empty() {
            self.state.clone()
        } else {
            format!("{} {}", self.state, self.unit)
        }
    }
}

/// States as people read them: "On", "Off", a climate's current temperature, a rounded number.
fn display_state(id: &str, state: &str, attributes: &Value) -> String {
    let domain = id.split('.').next().unwrap_or("");
    match (domain, state) {
        (_, "unavailable") => "Unavailable".into(),
        (_, "unknown") => "—".into(),
        ("climate", _) => attributes["current_temperature"]
            .as_f64()
            .map_or_else(|| capitalize(state), |t| format!("{t:.1}°")),
        ("scene", _) => "Scene".into(),
        (_, "on") => "On".into(),
        (_, "off") => "Off".into(),
        _ => match state.parse::<f64>() {
            // Keep short readings readable: at most one decimal.
            Ok(n) if n.fract() != 0. && state.len() > 4 => format!("{n:.1}"),
            _ => capitalize(state),
        },
    }
}

fn capitalize(text: &str) -> String {
    let text = text.replace('_', " ");
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub enum Status {
    #[default]
    Off,
    Connecting,
    Connected,
    Failed(String),
}

pub enum Command {
    /// Connect (or reconnect) with these settings and watch these entities.
    Configure(HomeAssistantSettings, Vec<String>),
    Stop,
}

pub enum Event {
    Status(Status),
    /// Every entity, for the picker.
    All(Vec<Entity>),
    Changed(Entity),
}

pub struct Service {
    sender: mpsc::Sender<Command>,
    pub receiver: mpsc::Receiver<Event>,
    configured: Option<(HomeAssistantSettings, Vec<String>)>,
}

impl Service {
    pub fn new() -> Result<Self, String> {
        let (sender, commands) = mpsc::channel();
        let (events, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("luma-home-assistant".into())
            .spawn(move || worker(&commands, &events))
            .map_err(|e| format!("Could not start Home Assistant worker: {e}"))?;
        Ok(Self {
            sender,
            receiver,
            configured: None,
        })
    }
    /// Keep the connection matching what Home needs; reconnects only when that changes.
    pub fn sync(&mut self, wanted: Option<(HomeAssistantSettings, Vec<String>)>) {
        if self.configured == wanted {
            return;
        }
        self.configured = wanted.clone();
        let _ = self.sender.send(match wanted {
            Some((settings, entities)) => Command::Configure(settings, entities),
            None => Command::Stop,
        });
    }
    /// Read every state again (the picker was opened).
    pub fn refresh(&mut self) {
        if let Some((settings, entities)) = self.configured.clone() {
            let _ = self.sender.send(Command::Configure(settings, entities));
        }
    }
}

#[derive(Default)]
pub struct HaState {
    pub status: Status,
    pub entities: BTreeMap<String, Entity>,
}

impl HaState {
    pub fn accept(&mut self, event: Event) {
        match event {
            Event::Status(status) => self.status = status,
            Event::All(list) => {
                self.entities = list.into_iter().map(|e| (e.id.clone(), e)).collect();
            }
            Event::Changed(entity) => {
                self.entities.insert(entity.id.clone(), entity);
            }
        }
    }
    /// The picker's order: readings and lights first, then everything else by name.
    pub fn sorted(&self) -> Vec<&Entity> {
        let rank = |domain: &str| match domain {
            "sensor" => 0,
            "light" => 1,
            "scene" | "input_select" | "select" => 2,
            "climate" => 3,
            "switch" => 4,
            "binary_sensor" => 5,
            "cover" | "media_player" => 6,
            _ => 7,
        };
        let mut list: Vec<_> = self.entities.values().collect();
        list.sort_by(|a, b| {
            (rank(a.domain()), a.name.to_lowercase())
                .cmp(&(rank(b.domain()), b.name.to_lowercase()))
        });
        list
    }
}

/// `ws(s)://host:port/api/websocket` from the base URL people type.
pub fn websocket_url(base: &str) -> Option<String> {
    let base = base.trim().trim_end_matches('/');
    let rest = base
        .strip_prefix("http://")
        .map(|rest| ("ws://", rest))
        .or_else(|| base.strip_prefix("https://").map(|rest| ("wss://", rest)))?;
    let host = rest.1.split('/').next()?;
    if host.is_empty() || host.contains(['@', ' ']) {
        return None;
    }
    Some(format!("{}{host}/api/websocket", rest.0))
}

type Socket = tungstenite::WebSocket<MaybeTlsStream<TcpStream>>;

fn connect(settings: &HomeAssistantSettings) -> Result<Socket, String> {
    let url = websocket_url(&settings.url)
        .ok_or("Enter the Home Assistant address as http://… or https://…")?;
    let host_port = url
        .split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or("");
    let with_port = if host_port.contains(':') {
        host_port.to_owned()
    } else if url.starts_with("wss://") {
        format!("{host_port}:443")
    } else {
        format!("{host_port}:80")
    };
    let address = with_port
        .to_socket_addrs()
        .map_err(|_| {
            "Home Assistant's name could not be found. Try its IP address (e.g. http://192.168.1.20:8123).".to_owned()
        })?
        .next()
        .ok_or("Home Assistant's name could not be found.")?;
    let stream = TcpStream::connect_timeout(&address, Duration::from_secs(6))
        .map_err(|e| format!("Home Assistant could not be reached: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(8)))
        .map_err(|e| e.to_string())?;
    let (mut socket, _) = tungstenite::client_tls(url.as_str(), stream)
        .map_err(|e| format!("Home Assistant connection failed: {e}"))?;
    // Authenticate.
    let hello = read_json(&mut socket)?;
    if hello["type"] != "auth_required" {
        return Err("This address does not look like Home Assistant.".into());
    }
    send(
        &mut socket,
        &json!({"type":"auth","access_token":settings.token}),
    )?;
    let reply = read_json(&mut socket)?;
    if reply["type"] != "auth_ok" {
        return Err(
            "Home Assistant refused the access token. Create a new long-lived token.".into(),
        );
    }
    if let MaybeTlsStream::Plain(stream) = socket.get_ref() {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    }
    #[allow(unreachable_patterns)]
    if let MaybeTlsStream::Rustls(stream) = socket.get_ref() {
        let _ = stream
            .sock
            .set_read_timeout(Some(Duration::from_millis(500)));
    }
    Ok(socket)
}

/// Signs in once, exactly as the widget does, and hangs up: for the phone page's check.
pub fn check(settings: &HomeAssistantSettings) -> Result<(), String> {
    let mut socket = connect(settings)?;
    let _ = socket.close(None);
    Ok(())
}

fn send(socket: &mut Socket, value: &Value) -> Result<(), String> {
    socket
        .send(Message::text(value.to_string()))
        .map_err(|e| e.to_string())
}

fn read_json(socket: &mut Socket) -> Result<Value, String> {
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => {
                return serde_json::from_str(text.as_str()).map_err(|e| e.to_string());
            }
            Ok(Message::Close(_)) => return Err("Home Assistant closed the connection.".into()),
            Ok(_) => {}
            Err(error) => return Err(error.to_string()),
        }
    }
}

/// `subscribe_entities` sends compressed states: `a` adds, `c` changes (`+` new values).
fn compressed(id: &str, value: &Value, previous: Option<&Entity>) -> Option<Entity> {
    let full = |state: &Value, attributes: &Value| {
        Entity::from_state(&json!({"entity_id": id, "state": state, "attributes": attributes}))
    };
    if let Some(change) = value.get("+") {
        let mut entity = previous?.clone();
        let attributes = change.get("a").cloned().unwrap_or(Value::Null);
        if let Some(state) = change.get("s").and_then(Value::as_str) {
            entity.state = display_state(id, state, &attributes);
        } else if attributes.get("current_temperature").is_some() {
            entity.state = display_state(id, "", &attributes);
        }
        if let Some(unit) = attributes
            .get("unit_of_measurement")
            .and_then(Value::as_str)
        {
            entity.unit = unit.to_owned();
        }
        if let Some(name) = attributes.get("friendly_name").and_then(Value::as_str) {
            entity.name = name.to_owned();
        }
        return Some(entity);
    }
    full(&value["s"], &value["a"])
}

fn session(
    settings: &HomeAssistantSettings,
    watched: &[String],
    commands: &mpsc::Receiver<Command>,
    events: &mpsc::Sender<Event>,
) -> Result<Option<Command>, String> {
    let mut socket = connect(settings)?;
    let _ = events.send(Event::Status(Status::Connected));
    send(&mut socket, &json!({"id":1,"type":"get_states"}))?;
    if !watched.is_empty() {
        send(
            &mut socket,
            &json!({"id":2,"type":"subscribe_entities","entity_ids":watched}),
        )?;
    }
    let mut known: BTreeMap<String, Entity> = BTreeMap::new();
    let mut ping = Instant::now();
    loop {
        if let Ok(command) = commands.try_recv() {
            let _ = socket.close(None);
            return Ok(Some(command));
        }
        if ping.elapsed() > Duration::from_secs(30) {
            send(&mut socket, &json!({"id":3,"type":"ping"}))?;
            ping = Instant::now();
        }
        let message = match socket.read() {
            Ok(Message::Text(text)) => text,
            Ok(Message::Close(_)) => return Err("Home Assistant closed the connection.".into()),
            Ok(_) => continue,
            Err(tungstenite::Error::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(error) => return Err(error.to_string()),
        };
        let Ok(value) = serde_json::from_str::<Value>(message.as_str()) else {
            continue;
        };
        if value["id"] == 1 && value["type"] == "result" {
            let list: Vec<Entity> = value["result"]
                .as_array()
                .map(|items| items.iter().filter_map(Entity::from_state).collect())
                .unwrap_or_default();
            for entity in &list {
                known.insert(entity.id.clone(), entity.clone());
            }
            let _ = events.send(Event::All(list));
        } else if value["id"] == 2 && value["type"] == "event" {
            let event = &value["event"];
            for (key, entries) in [("a", &event["a"]), ("c", &event["c"])] {
                let Some(map) = entries.as_object() else {
                    continue;
                };
                for (id, entry) in map {
                    let previous = known.get(id);
                    let entity = if key == "a" {
                        compressed(id, entry, None)
                    } else {
                        compressed(id, entry, previous)
                    };
                    if let Some(entity) = entity {
                        known.insert(id.clone(), entity.clone());
                        let _ = events.send(Event::Changed(entity));
                    }
                }
            }
        }
    }
}

fn worker(commands: &mpsc::Receiver<Command>, events: &mpsc::Sender<Event>) {
    let mut current: Option<(HomeAssistantSettings, Vec<String>)> = None;
    let mut retry = Duration::from_secs(5);
    loop {
        let Some((settings, watched)) = current.clone() else {
            match commands.recv() {
                Ok(Command::Configure(settings, watched)) => current = Some((settings, watched)),
                Ok(Command::Stop) => {}
                Err(_) => return,
            }
            continue;
        };
        let _ = events.send(Event::Status(Status::Connecting));
        match session(&settings, &watched, commands, events) {
            Ok(Some(Command::Configure(settings, watched))) => {
                current = Some((settings, watched));
                retry = Duration::from_secs(5);
            }
            Ok(Some(Command::Stop)) | Ok(None) => {
                current = None;
                let _ = events.send(Event::Status(Status::Off));
            }
            Err(error) => {
                let _ = events.send(Event::Status(Status::Failed(error)));
                // Wait before reconnecting, unless the configuration changes.
                match commands.recv_timeout(retry) {
                    Ok(Command::Configure(settings, watched)) => {
                        current = Some((settings, watched));
                        retry = Duration::from_secs(5);
                    }
                    Ok(Command::Stop) => {
                        current = None;
                        let _ = events.send(Event::Status(Status::Off));
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        retry = (retry * 2).min(Duration::from_secs(300));
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A loopback stand-in for Home Assistant's WebSocket API.
    #[test]
    fn worker_authenticates_lists_states_and_follows_changes() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut socket = tungstenite::accept(stream).unwrap();
                let send = |socket: &mut tungstenite::WebSocket<TcpStream>, value: Value| {
                    socket.send(Message::text(value.to_string())).unwrap();
                };
                let read = |socket: &mut tungstenite::WebSocket<TcpStream>| -> Value {
                    loop {
                        if let Message::Text(text) = socket.read().unwrap() {
                            return serde_json::from_str(text.as_str()).unwrap();
                        }
                    }
                };
                send(&mut socket, json!({"type":"auth_required"}));
                let auth = read(&mut socket);
                if auth["access_token"] != "good" {
                    send(&mut socket, json!({"type":"auth_invalid"}));
                    continue;
                }
                send(&mut socket, json!({"type":"auth_ok"}));
                let get = read(&mut socket);
                assert_eq!(get["type"], "get_states");
                let subscribe = read(&mut socket);
                assert_eq!(subscribe["type"], "subscribe_entities");
                assert_eq!(subscribe["entity_ids"], json!(["sensor.living"]));
                send(
                    &mut socket,
                    json!({"id":1,"type":"result","success":true,"result":[
                        {"entity_id":"sensor.living","state":"21.3","attributes":{"friendly_name":"Living room","unit_of_measurement":"°C"}},
                        {"entity_id":"light.desk","state":"off","attributes":{"friendly_name":"Desk"}}
                    ]}),
                );
                send(
                    &mut socket,
                    json!({"id":2,"type":"event","event":{"a":{"sensor.living":{"s":"21.3","a":{"friendly_name":"Living room","unit_of_measurement":"°C"}}}}}),
                );
                send(
                    &mut socket,
                    json!({"id":2,"type":"event","event":{"c":{"sensor.living":{"+":{"s":"22.8"}}}}}),
                );
                // Keep the connection open until the client goes away.
                while socket.read().is_ok() {}
            }
        });
        let mut service = Service::new().unwrap();
        let url = format!("http://{address}");
        service.sync(Some((
            HomeAssistantSettings {
                url: url.clone(),
                token: "bad".into(),
            },
            vec!["sensor.living".into()],
        )));
        let mut state = HaState::default();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !matches!(state.status, Status::Failed(_)) && Instant::now() < deadline {
            if let Ok(event) = service.receiver.recv_timeout(Duration::from_millis(200)) {
                state.accept(event);
            }
        }
        assert!(matches!(&state.status, Status::Failed(e) if e.contains("token")));
        service.sync(Some((
            HomeAssistantSettings {
                url,
                token: "good".into(),
            },
            vec!["sensor.living".into()],
        )));
        let deadline = Instant::now() + Duration::from_secs(10);
        while state
            .entities
            .get("sensor.living")
            .map(Entity::value)
            .as_deref()
            != Some("22.8 °C")
            && Instant::now() < deadline
        {
            if let Ok(event) = service.receiver.recv_timeout(Duration::from_millis(200)) {
                state.accept(event);
            }
        }
        assert_eq!(state.status, Status::Connected);
        assert_eq!(state.entities["sensor.living"].value(), "22.8 °C");
        assert_eq!(state.sorted()[0].id, "sensor.living");
        assert_eq!(state.entities["light.desk"].state, "Off");
        service.sync(None);
    }

    #[test]
    fn urls() {
        assert_eq!(
            websocket_url("http://homeassistant.local:8123/").as_deref(),
            Some("ws://homeassistant.local:8123/api/websocket")
        );
        assert_eq!(
            websocket_url("https://ha.example.com").as_deref(),
            Some("wss://ha.example.com/api/websocket")
        );
        assert_eq!(websocket_url("homeassistant.local"), None);
    }
    #[test]
    fn states_read_naturally() {
        let e = Entity::from_state(&json!({"entity_id":"sensor.living_temp","state":"21.456","attributes":{"friendly_name":"Living room","unit_of_measurement":"°C"}})).unwrap();
        assert_eq!(e.value(), "21.5 °C");
        let light =
            Entity::from_state(&json!({"entity_id":"light.desk","state":"on","attributes":{}}))
                .unwrap();
        assert_eq!(light.state, "On");
        assert_eq!(light.name, "light.desk");
        let select = Entity::from_state(&json!({"entity_id":"input_select.scene","state":"movie_night","attributes":{"friendly_name":"Scene"}})).unwrap();
        assert_eq!(select.state, "Movie night");
    }
    #[test]
    fn compressed_changes_update_the_known_entity() {
        let base = Entity::from_state(&json!({"entity_id":"sensor.t","state":"20","attributes":{"friendly_name":"T","unit_of_measurement":"°C"}})).unwrap();
        let changed = compressed("sensor.t", &json!({"+":{"s":"22"}}), Some(&base)).unwrap();
        assert_eq!(changed.value(), "22 °C");
        let added = compressed(
            "light.x",
            &json!({"s":"off","a":{"friendly_name":"X"}}),
            None,
        )
        .unwrap();
        assert_eq!((added.name.as_str(), added.state.as_str()), ("X", "Off"));
    }
}
