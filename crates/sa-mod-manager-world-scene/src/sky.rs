//! The light of the sky over a world: where the sun stands, the colours of its light and of
//! the sky around it, and what the weather does to them. Without a time of day or weather it
//! is the light the map has always had.

/// The direction toward the sun, the colour of its direct light and the colour of the light
/// that falls from the whole sky, with the colour of the air at the horizon and how far one
/// sees in it (1 is as far as on a clear day).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky
{
    pub toward_sun: [f32; 3],
    pub sunlight: [f32; 3],
    pub skylight: [f32; 3],
    pub air: [f32; 3],
    pub air_reach: f32,
}

/// The weather over the world: how much of the sun reaches it, and how far one sees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weather
{
    #[default]
    Clear,
    Overcast,
    Fog,
}

impl Weather
{
    /// The next weather, round from the clearest to the foggiest and back.
    #[must_use]
    pub fn next(self) -> Self
    {
        return match self
        {
            Self::Clear => Self::Overcast,
            Self::Overcast => Self::Fog,
            Self::Fog => Self::Clear,
        };
    }

    /// Its name as the window shows it.
    #[must_use]
    pub fn name(self) -> &'static str
    {
        return match self
        {
            Self::Clear => "Clear",
            Self::Overcast => "Overcast",
            Self::Fog => "Fog",
        };
    }
}

/// Where the sun stands by day with no time chosen: to the upper left, as whoever draws a map
/// has it, so that hills look like hills and not like hollows.
pub const DAY_TOWARD_SUN: [f32; 3] = [-0.342, 0.326, 0.881];
/// What a surface that looks straight up gets in that light.
pub const DAY_SUNLIGHT: [f32; 3] = [0.92, 0.84, 0.70];
pub const DAY_SKYLIGHT: [f32; 3] = [0.58, 0.64, 0.73];
/// The air at the horizon on a clear day.
pub const DAY_AIR: [f32; 3] = [0.62, 0.74, 0.86];
/// Where the moon stands at night: the sun of the dark, softer and bluish.
const MOON: [f32; 3] = [0.25, 0.35, 0.90];

impl Default for Sky
{
    fn default() -> Self
    {
        return Self::day();
    }
}

impl Sky
{
    /// The light the map has always had.
    #[must_use]
    pub const fn day() -> Self
    {
        return Self { toward_sun: DAY_TOWARD_SUN, sunlight: DAY_SUNLIGHT, skylight: DAY_SKYLIGHT, air: DAY_AIR, air_reach: 1.0 };
    }

    /// The light at a time of day, in hours from 0 to 24. The sun rises in the east at six,
    /// stands high in the south at noon and sets in the west at eighteen; the rest is night.
    #[must_use]
    pub fn at_hour(hour: f32) -> Self
    {
        let hour = hour.rem_euclid(24.0);
        let angle = (hour - 6.0) / 12.0 * std::f32::consts::PI;
        let high = angle.sin();
        if high <= 0.0
        {
            // Night: the moon stands to the side, and its light is weak and blue. Near dusk and
            // dawn it keeps some of the warmth that is leaving or coming.
            let dusk = if hour >= 18.0 { (1.0 - (hour - 18.0) / 2.0).clamp(0.0, 1.0) } else { (1.0 - hour / 2.0).clamp(0.0, 1.0) };
            let mix = |night: [f32; 3], edge: [f32; 3]| return [night[0] + (edge[0] - night[0]) * dusk, night[1] + (edge[1] - night[1]) * dusk, night[2] + (edge[2] - night[2]) * dusk];
            return Self {
                toward_sun: unit(MOON),
                sunlight: mix([0.10, 0.12, 0.18], [0.34, 0.24, 0.24]),
                skylight: mix([0.055, 0.07, 0.12], [0.24, 0.23, 0.32]),
                air: mix([0.06, 0.08, 0.14], [0.36, 0.30, 0.34]),
                air_reach: 0.7,
            };
        }
        // The sun's path: east in the morning, south at noon, west in the evening.
        let toward_sun = unit([angle.cos(), -0.5 * high, high.max(0.06)]);
        let day = smooth(0.0, 0.28, high);
        let warm = [1.0_f32, 0.60, 0.36];
        let white = DAY_SUNLIGHT;
        let sky_dusk = [0.36_f32, 0.32, 0.44];
        let strength = 0.58 + 0.42 * day;
        let between = |from: [f32; 3], to: [f32; 3], share: f32, scale: f32| {
            let [a, b, c] = from;
            let [x, y, z] = to;
            return [(a + (x - a) * share) * scale, (b + (y - b) * share) * scale, (c + (z - c) * share) * scale];
        };
        let sunlight = between(warm, white, day, strength);
        let skylight = between(sky_dusk, DAY_SKYLIGHT, day, 1.0);
        let horizon = [0.40_f32, 0.34, 0.44];
        let air = between(horizon, DAY_AIR, day, 1.0);
        return Self { toward_sun, sunlight, skylight, air, air_reach: 1.0 };
    }

    /// The same light under a weather: overcast spreads the sun into a grey sky, and fog keeps
    /// even less of it and closes the horizon in.
    #[must_use]
    pub fn in_weather(self, weather: Weather) -> Self
    {
        let grey = |color: [f32; 3]| return (color[0] + color[1] + color[2]) / 3.0;
        return match weather
        {
            Weather::Clear => self,
            Weather::Overcast =>
            {
                let all = grey(self.skylight);
                let sky = [all, all * 1.03, all * 1.08];
                let air = self.air.map(|channel| return channel * 0.45 + 0.30);
                Self { sunlight: self.sunlight.map(|channel| return channel * 0.25), skylight: sky, air, air_reach: 0.75, ..self }
            }
            Weather::Fog =>
            {
                let all = grey(self.skylight) * 1.05;
                let sky = [all, all * 1.02, all * 1.04];
                let air = self.air.map(|channel| return channel * 0.35 + 0.42);
                Self { sunlight: self.sunlight.map(|channel| return channel * 0.12), skylight: sky, air, air_reach: 0.30, ..self }
            }
        };
    }
}

fn smooth(from: f32, to: f32, value: f32) -> f32
{
    let share = ((value - from) / (to - from)).clamp(0.0, 1.0);
    return share * share * (3.0 - 2.0 * share);
}

fn unit([x, y, z]: [f32; 3]) -> [f32; 3]
{
    let length = (x * x + y * y + z * z).sqrt().max(f32::MIN_POSITIVE);
    return [x / length, y / length, z / length];
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_day_without_an_hour_is_the_light_of_the_map()
    {
        assert_eq!(Sky::day(), Sky { toward_sun: DAY_TOWARD_SUN, sunlight: DAY_SUNLIGHT, skylight: DAY_SKYLIGHT, air: DAY_AIR, air_reach: 1.0 });
    }

    #[test]
    fn the_sun_rises_in_the_east_stands_high_at_noon_and_sets_in_the_west()
    {
        let morning = Sky::at_hour(8.0);
        let noon = Sky::at_hour(12.0);
        let evening = Sky::at_hour(16.0);
        assert!(morning.toward_sun[0] > 0.0, "east in the morning: {:?}", morning.toward_sun);
        assert!(evening.toward_sun[0] < 0.0, "west in the evening: {:?}", evening.toward_sun);
        assert!(noon.toward_sun[2] > morning.toward_sun[2] && noon.toward_sun[2] > evening.toward_sun[2], "highest at noon");
        for sky in [morning, noon, evening]
        {
            let length = (sky.toward_sun[0].powi(2) + sky.toward_sun[1].powi(2) + sky.toward_sun[2].powi(2)).sqrt();
            assert!((length - 1.0).abs() < 1e-4, "{length}");
            assert!(sky.toward_sun[2] > 0.0, "above the horizon");
        }
        let dawn = Sky::at_hour(6.5);
        assert!(dawn.sunlight[0] - dawn.sunlight[2] > noon.sunlight[0] - noon.sunlight[2], "warmer near the horizon");
    }

    #[test]
    fn the_night_is_dark_cool_and_lit_by_the_moon()
    {
        let night = Sky::at_hour(1.0);
        let noon = Sky::at_hour(12.0);
        let brightness = |sky: &Sky| return sky.sunlight.iter().chain(&sky.skylight).sum::<f32>();
        assert!(brightness(&night) < brightness(&noon) * 0.4, "{} and {}", brightness(&night), brightness(&noon));
        assert!(night.skylight[2] > night.skylight[0], "cool light: {:?}", night.skylight);
        assert!(night.toward_sun[2] > 0.0, "above the horizon");
        assert_eq!(Sky::at_hour(25.0), Sky::at_hour(1.0), "the day turns");
        assert_eq!(Sky::at_hour(-1.0), Sky::at_hour(23.0));
    }

    #[test]
    fn overcast_and_fog_take_away_the_direct_sun_and_close_the_horizon()
    {
        let clear = Sky::day();
        let overcast = clear.in_weather(Weather::Overcast);
        let fog = clear.in_weather(Weather::Fog);
        let direct = |sky: &Sky| return sky.sunlight.iter().sum::<f32>();
        assert!(direct(&overcast) < direct(&clear) * 0.4 && direct(&fog) < direct(&overcast), "less sun in each");
        assert!(clear.air_reach > overcast.air_reach && overcast.air_reach > fog.air_reach, "one sees less far");
        assert_eq!(clear.in_weather(Weather::Clear), clear);
        // At night the weather stays dark instead of lighting the sky grey.
        let night = Sky::at_hour(1.0).in_weather(Weather::Overcast);
        assert!(night.skylight.iter().sum::<f32>() < clear.skylight.iter().sum::<f32>() * 0.4);
        assert_eq!([Weather::Clear.next(), Weather::Overcast.next(), Weather::Fog.next()], [Weather::Overcast, Weather::Fog, Weather::Clear]);
    }
}
