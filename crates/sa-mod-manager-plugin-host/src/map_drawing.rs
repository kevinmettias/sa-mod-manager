//! The `map_drawing` response: a map as shapes that a module hands to the host. As
//! with a picture, the answer says where in the module's memory the drawing is, and
//! the host copies it out once.

use sa_mod_manager_map_drawing::MapDrawing;
use serde::Deserialize;

#[derive(Deserialize)]
struct MapDrawingResponse
{
    #[serde(default)]
    drawing: Option<DrawingPlace>,
    #[serde(default)]
    parts: Option<usize>,
    #[serde(default)]
    finest: Option<f32>,
}

#[derive(Deserialize)]
struct DrawingPlace
{
    ptr: u32,
    len: u32,
}

/// The most parts a map may come in.
const MOST_PARTS: usize = 4096;

/// One part of a map, as a module answered with it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DrawingPart
{
    /// None for a part that has nothing in it, or a game without a drawing.
    pub(crate) drawing: Option<MapDrawing>,
    /// How many parts there are.
    pub(crate) parts: usize,
}

/// Decode a `map_drawing` response. `memory` is the module's linear memory.
pub(crate) fn decode_response(text: &str, memory: &[u8]) -> Result<DrawingPart, String>
{
    let response: MapDrawingResponse = serde_json::from_str(text).map_err(|err| return err.to_string())?;
    let parts = response.parts.unwrap_or(1);
    if !(1..=MOST_PARTS).contains(&parts)
    {
        return Err(format!("a map in {parts} parts; it can have 1 to {MOST_PARTS}"));
    }
    let finest = response.finest;
    let drawing = decode_drawing(response, memory)?;
    let drawing = match (drawing, finest)
    {
        (Some(drawing), Some(finest)) => Some(drawing.seen_from_above(finest)),
        (drawing, _) => drawing,
    };
    return Ok(DrawingPart { drawing, parts });
}

fn decode_drawing(response: MapDrawingResponse, memory: &[u8]) -> Result<Option<MapDrawing>, String>
{
    let Some(DrawingPlace { ptr, len }) = response.drawing else
    {
        return Ok(None);
    };
    let place = usize::try_from(ptr).ok().zip(usize::try_from(len).ok());
    let bytes = place
        .and_then(|(start, length)| return memory.get(start..start.checked_add(length)?))
        .ok_or_else(|| return format!("the drawing at {ptr} with {len} bytes lies outside the module's {} bytes of memory", memory.len()))?;
    return MapDrawing::from_bytes(bytes).map(Some);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use sa_mod_manager_map_drawing::Corner;

    #[test]
    fn a_drawing_is_copied_out_of_the_module()
    {
        let corner = |x: f32, y: f32| return Corner { place: [x, y], color: [1, 2, 3] };
        let drawing = MapDrawing::flat(vec![corner(0.0, 0.0), corner(9.0, 0.0), corner(0.0, 9.0)], vec![[0, 1, 2]]);
        let bytes = drawing.to_bytes();
        let memory = [vec![7; 16], bytes.clone(), vec![7; 5]].concat();
        let answer = |ptr: usize, len: usize| return decode_response(&format!(r#"{{"drawing":{{"ptr":{ptr},"len":{len}}}}}"#), &memory);
        assert_eq!(answer(16, bytes.len()), Ok(DrawingPart { drawing: Some(drawing), parts: 1 }));
        assert!(answer(16, bytes.len() + 6).expect_err("too long").contains("outside"));
        assert!(answer(16, bytes.len() - 1).expect_err("cut short").contains("cut short"));
        assert_eq!(decode_response(r#"{"drawing":null}"#, &memory), Ok(DrawingPart { drawing: None, parts: 1 }));
        assert_eq!(decode_response(r#"{"drawing":null,"parts":7}"#, &memory).map(|part| return part.parts), Ok(7));
        assert!(decode_response(r#"{"drawing":null,"parts":0}"#, &memory).is_err());
        assert!(decode_response(r#"{"drawing":{"ptr":0}}"#, &memory).is_err());
    }

    #[test]
    fn what_is_hidden_from_above_is_left_out_when_the_module_asks_for_it()
    {
        let corner = |x: f32, y: f32| return Corner { place: [x, y], color: [1, 2, 3] };
        let mut drawing = MapDrawing::flat(vec![corner(0.0, 0.0), corner(9.0, 0.0), corner(0.0, 9.0)].repeat(2), vec![[0, 1, 2], [3, 4, 5]]);
        drawing.heights = vec![5.0, 5.0, 5.0, 1.0, 1.0, 1.0];
        let memory = drawing.to_bytes();
        let answer = |more: &str| {
            let text = format!(r#"{{"drawing":{{"ptr":0,"len":{}}},"parts":3{more}}}"#, memory.len());
            let part = decode_response(&text, &memory).expect("a part");
            return (part.parts, part.drawing.expect("it has shapes").heights);
        };
        assert_eq!(answer(""), (3, drawing.heights.clone()));
        assert_eq!(answer(r#","finest":0.5"#), (3, vec![5.0; 3]));
    }
}
