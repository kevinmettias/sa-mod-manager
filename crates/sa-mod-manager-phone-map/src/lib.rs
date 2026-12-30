//! The map on a phone or tablet beside a game that fills the only screen.
//!
//! For as long as a [`PhoneMap`] is there, this PC answers in the home network with one page
//! that can only be looked at. Who does not have its address, with a key that is made anew
//! each time, learns nothing: not which game it is, and not that there is a map. Nothing can
//! be changed over it, and no answer has a file name, a folder or the name of anybody.
//!
//! The crate knows no game. Whoever opens the map tells it what to show, see [`content`].

pub mod content;
mod connection;
mod home_network;
mod key;
mod page;
mod qr_code;
mod request;

pub use self::home_network::own_address;
pub use self::qr_code::{QrCode, qr_code};

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use serde::Serialize;

use self::content::{Now, Picture, Places, Way};
use self::page::Shown;

/// Where it is asked for first. Another one is taken when a program has it already.
const USUAL_PORT: u16 = 8430;

/// How long the last call to the own door may take, which ends the waiting for others.
const LAST_CALL: Duration = Duration::from_millis(300);

/// A page in the home network, for as long as this is kept.
pub struct PhoneMap
{
    at: SocketAddrV4,
    key: String,
    shown: Arc<Shown>,
}

impl PhoneMap
{
    /// Answer at this address of the PC from now on.
    ///
    /// # Errors
    /// When Windows gives neither a port at this address nor a random key.
    pub fn open(address: Ipv4Addr) -> io::Result<Self>
    {
        let listener = TcpListener::bind((address, USUAL_PORT)).or_else(|_| return TcpListener::bind((address, 0)))?;
        let SocketAddr::V4(at) = listener.local_addr()? else
        {
            return Err(io::Error::other("the address is none of the home network"));
        };
        let key = key::new_key()?;
        let shown = Arc::new(Shown::new(&key));
        let answering = Arc::clone(&shown);
        std::thread::Builder::new().name("phone-map".to_string()).spawn(move || connection::answer_all(&listener, &answering))?;
        return Ok(Self { at, key, shown });
    }

    /// What is typed into the phone.
    #[must_use]
    pub fn address(&self) -> String
    {
        return format!("http://{}/{}/", self.at, self.key);
    }

    /// How long ago a phone asked for something; nothing before the first time.
    #[must_use]
    pub fn asked_ago(&self) -> Option<Duration>
    {
        return self.shown.asked_ago();
    }

    /// Show another city.
    pub fn show_picture(&self, picture: Picture)
    {
        self.shown.set_picture(picture);
    }

    /// The game's own icons, by the numbers that [`content::Kind::icon`] has.
    pub fn show_icons(&self, icons: Vec<Picture>)
    {
        self.shown.set_icons(icons);
    }

    /// Show what is on the map.
    ///
    /// # Errors
    /// When it cannot be written down.
    pub fn show_places(&self, places: &Places) -> Result<(), String>
    {
        self.shown.set_places(written(places)?);
        return Ok(());
    }

    /// The way that is planned, or none.
    ///
    /// # Errors
    /// As above.
    pub fn show_way(&self, way: Option<&Way>) -> Result<(), String>
    {
        self.shown.set_way(written(&way)?);
        return Ok(());
    }

    /// Where the player is now.
    pub fn show_now(&self, now: Now)
    {
        self.shown.set_now(now);
    }
}

fn written(what: &impl Serialize) -> Result<Vec<u8>, String>
{
    return serde_json::to_vec(what).map_err(|err| return err.to_string());
}

impl Drop for PhoneMap
{
    /// The port is free again and nothing is answered any more.
    fn drop(&mut self)
    {
        self.shown.is_over.store(true, Ordering::SeqCst);
        // The thread waits for somebody to call. This one is the last.
        drop(TcpStream::connect_timeout(&SocketAddr::V4(self.at), LAST_CALL));
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
