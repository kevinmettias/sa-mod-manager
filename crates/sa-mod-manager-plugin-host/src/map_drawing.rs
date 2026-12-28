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
}

#[derive(Deserialize)]
struct DrawingPlace
{
    ptr: u32,
    len: u32,
}

/// Decode a `map_drawing` response. `memory` is the module's linear memory.
pub(crate) fn decode_response(text: &str, memory: &[u8]) -> Result<Option<MapDrawing>, String>
{
    let response: MapDrawingResponse = serde_json::from_str(text).map_err(|err| return err.to_string())?;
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
        let drawing = MapDrawing { corners: vec![corner(0.0, 0.0), corner(9.0, 0.0), corner(0.0, 9.0)], triangles: vec![[0, 1, 2]] };
        let bytes = drawing.to_bytes();
        let memory = [vec![7; 16], bytes.clone(), vec![7; 5]].concat();
        let answer = |ptr: usize, len: usize| return decode_response(&format!(r#"{{"drawing":{{"ptr":{ptr},"len":{len}}}}}"#), &memory);
        assert_eq!(answer(16, bytes.len()), Ok(Some(drawing)));
        assert!(answer(16, bytes.len() + 6).expect_err("too long").contains("outside"));
        assert!(answer(16, bytes.len() - 1).expect_err("cut short").contains("cut short"));
        assert_eq!(decode_response(r#"{"drawing":null}"#, &memory), Ok(None));
        assert!(decode_response(r#"{"drawing":{"ptr":0}}"#, &memory).is_err());
    }
}
