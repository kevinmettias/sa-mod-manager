
    use super::*;
    use super::super::map_picture::ENLARGED_LEVELS;
    use crate::capabilities::world_map::MapImage;

    fn picture() -> Arc<MapPicture>
    {
        let image = MapImage { width: 600, height: 40, rgba: vec![9; 600 * 40 * 4] };
        return Arc::new(MapPicture::build(&image).expect("a picture"));
    }

    #[test]
    fn a_tile_is_uploaded_once_and_dropped_with_its_picture()
    {
        let context = egui::Context::default();
        let first = picture();
        let mut textures = MapTextures::default();
        textures.begin(&first, MapLook::Original);
        let placed = textures.tile(&context, &first, (ENLARGED_LEVELS, 1, 0), [0.0, 0.0, 1.0]).expect("a tile");
        assert_eq!(textures.tiles.get(&(ENLARGED_LEVELS, 1, 0)).map(|tile| return tile.size), Some([600 - 510, 40]));
        assert!(!textures.finish());
        textures.begin(&first, MapLook::Original);
        assert_eq!(textures.tile(&context, &first, (ENLARGED_LEVELS, 1, 0), [0.0, 0.0, 1.0]).map(|again| return again.layer), Some(placed.layer));
        assert!(textures.tile(&context, &first, (ENLARGED_LEVELS, 5, 0), [0.0, 0.0, 1.0]).is_none());

        let second = picture();
        textures.begin(&second, MapLook::Original);
        assert!(textures.tiles.is_empty());
        let new = textures.tile(&context, &second, (ENLARGED_LEVELS, 0, 0), [0.0, 0.0, 1.0]).expect("a tile");
        assert_ne!(new.layer, placed.layer, "the picture before keeps its layers while it fades");
        textures.begin(&second, MapLook::CalmDark);
        assert_eq!(textures.tiles.get(&(ENLARGED_LEVELS, 0, 0)).map(|tile| return tile.layer), Some(new.layer), "a look leaves every tile where it is");
        assert!(textures.before.is_none() || textures.before.as_ref().is_some_and(|before| return before.tiles.contains_key(&(ENLARGED_LEVELS, 1, 0))));
    }

    #[test]
    fn a_sharper_picture_comes_through_the_one_before()
    {
        let context = egui::Context::default();
        let (first, second) = (picture(), picture());
        let key = (ENLARGED_LEVELS, 1, 0);
        let mut textures = MapTextures::default();
        textures.begin(&first, MapLook::Original);
        assert!(textures.part_before(first.coarsest(), key).is_none(), "there was none before the first one");
        let placed = textures.part(&context, &first, key).expect("a tile");
        textures.finish();
        let before = |textures: &mut MapTextures| return textures.part_before(second.coarsest(), key);

        textures.begin(&second, MapLook::Original);
        assert_eq!(before(&mut textures).map(|(tile, share)| return (tile.layer, share)), Some((placed.layer, 0.0)));
        textures.part(&context, &second, key).expect("a tile");
        assert!(textures.finish(), "the next frame shows more of it");
        textures.begin(&second, MapLook::Original);
        assert!(before(&mut textures).is_some_and(|(tile, share)| return tile.layer == placed.layer && share < 1.0));
        textures.before.as_mut().expect("the one before").since = Instant::now().checked_sub(FADE);
        textures.begin(&second, MapLook::Original);
        assert_eq!(before(&mut textures).map(|(tile, share)| return (tile.layer, share)), None);
        assert!(!textures.finish());

        // A map of another size is another map.
        let image = MapImage { width: 300, height: 300, rgba: vec![9; 300 * 300 * 4] };
        textures.begin(&Arc::new(MapPicture::build(&image).expect("a picture")), MapLook::Original);
        assert!(before(&mut textures).is_none());
    }

    #[test]
    fn tiles_of_a_map_nobody_looks_at_are_let_go()
    {
        let context = egui::Context::default();
        let picture = picture();
        let mut textures = MapTextures::default();
        textures.begin(&picture, MapLook::Original);
        textures.tile(&context, &picture, (ENLARGED_LEVELS, 0, 0), [0.0, 0.0, 1.0]).expect("a tile");
        textures.let_go_unused();
        assert_eq!(textures.tiles.len(), 1, "it was drawn just now");
        textures.drawn_at = Instant::now().checked_sub(KEPT_UNUSED.saturating_mul(2));
        textures.let_go_unused();
        assert!(textures.tiles.is_empty());
    }

    #[test]
    fn a_tile_that_has_to_wait_is_drawn_from_a_coarser_one()
    {
        let context = egui::Context::default();
        let image = MapImage { width: 4096, height: 1024, rgba: vec![9; 4096 * 1024 * 4] };
        let picture = Arc::new(MapPicture::build(&image).expect("a picture"));
        let mut textures = MapTextures::default();
        let draw = |textures: &mut MapTextures| {
            textures.begin(&picture, MapLook::CalmDark);
            let parts: Vec<Rect> = (0..8).filter_map(|column| return textures.part(&context, &picture, (ENLARGED_LEVELS, column, 1))).map(|placement| return placement.uv).collect();
            return (parts, textures.finish());
        };
        let (parts, is_waiting) = draw(&mut textures);
        assert_eq!(parts.len(), 8, "nothing is left empty");
        assert!(is_waiting);
        // The last one: the eighth and second tile of the picture, on one of 256 by 64 that
        // shows a sixteenth of its size.
        let last = parts.last().expect("a part");
        let place = |pixel: f32| return (1.0 + pixel / 16.0) / LAYER_SIDE as f32;
        assert!((last.min.x - place(7.0 * 510.0)).abs() < 0.001 && (last.max.x - place(8.0 * 510.0)).abs() < 0.001);
        assert!((last.min.y - place(510.0)).abs() < 0.001 && (last.max.y - place(2.0 * 510.0)).abs() < 0.001);
        let (parts, is_waiting) = draw(&mut textures);
        assert!(!is_waiting);
        assert!(parts.iter().all(|part| return part.min.x < 0.01), "all eight are there");
    }

    #[test]
    fn a_compressed_tile_is_encoded_beside_the_window()
    {
        let context = egui::Context::default();
        let picture = picture();
        let mut textures = MapTextures::with_storage("bc7").expect("the bc7 strategy");
        textures.begin(&picture, MapLook::Original);
        let key = (ENLARGED_LEVELS, 1, 0);
        assert!(textures.tile(&context, &picture, key, [0.0, 0.0, 1.0]).is_none(), "the frame goes on without waiting for the encoder");
        let given_up = Instant::now() + Duration::from_secs(10);
        while !textures.tiles.contains_key(&key) && Instant::now() < given_up
        {
            std::thread::sleep(Duration::from_millis(2));
            textures.take_painted();
        }
        assert!(textures.tile(&context, &picture, key, [0.0, 0.0, 1.0]).is_some(), "it comes in a frame later");
    }

    #[test]
    fn while_a_fine_tile_is_painted_the_finest_one_that_is_ready_stands_in()
    {
        // Seen from close by, where the levels from 5 on are there and the coarsest is 9.
        let asked = |wanted: usize| return (wanted..=9).filter(|level| return is_worth_asking(*level, [wanted, 5.max(wanted)], *level == 9)).collect::<Vec<_>>();
        assert_eq!(asked(2), [2, 5, 9], "3 and 4 would have to be painted too");
        assert_eq!(asked(6), [6, 9], "it is as quickly there as any other");
    }

    #[test]
    fn a_tile_larger_than_the_picture_comes_when_it_is_painted()
    {
        let context = egui::Context::default();
        let picture = picture();
        let mut textures = MapTextures::default();
        textures.begin(&picture, MapLook::Original);
        let coarse = textures.part(&context, &picture, (0, 0, 0)).expect("a coarser tile stands in");
        assert_eq!(textures.visible_tiles(), [0, 1], "the preview does not count as the requested detail");
        assert_eq!(textures.tiles.keys().copied().collect::<Vec<_>>(), [(ENLARGED_LEVELS, 0, 0)], "nothing but the wanted one is painted");
        assert!(textures.finish());

        let given_up = std::time::Instant::now() + std::time::Duration::from_secs(180);
        while textures.is_waiting() && std::time::Instant::now() < given_up
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
            textures.begin(&picture, MapLook::Original);
            textures.part(&context, &picture, (0, 0, 0)).expect("a tile");
            textures.finish();
        }
        let sharp = textures.part(&context, &picture, (0, 0, 0)).expect("a tile");
        assert_eq!(textures.visible_tiles(), [2, 2]);
        assert_ne!(sharp, coarse);
        assert!(sharp.uv.max.x > 0.99, "the whole of it is shown");
        assert!(sharp.uv.max.x <= 1.0 && sharp.uv.max.y <= 1.0, "it stays in its layer");
        assert!(textures.easel.begun.is_empty());
    }

    #[test]
    fn a_large_view_keeps_its_visible_tiles_but_a_small_one_reuses_old_layers()
    {
        let mut textures = MapTextures::default();
        let tile = ColorImage::new([3, 3], egui::Color32::WHITE);
        for index in 0..64
        {
            textures.store((0, index, 0), [1, 1], tile.clone()).expect("a layer");
        }
        textures.frame = 1;
        assert_eq!(textures.free_layer(), Some(64), "all 64 tiles were visible last frame");
        textures.frame = 2;
        assert_eq!(textures.free_layer(), Some(0), "reuse an unseen tile before allocating more");
    }

    #[test]
    fn every_layer_taken_lets_go_of_the_stalest_tile_not_drawn_this_frame()
    {
        let tile = ColorImage::new([3, 3], egui::Color32::WHITE);
        let mut textures = MapTextures::default();
        let layers = usize::try_from(LAYERS).unwrap_or(0);
        for index in 0..layers
        {
            assert_eq!(textures.store((0, index, 0), [1, 1], tile.clone()), u32::try_from(index).ok(), "a free layer for each tile");
        }
        textures.frame = 1;
        // Half the tiles are drawn in this frame; the others were last drawn before it.
        for index in 0..layers / 2
        {
            textures.tiles.get_mut(&(0, index, 0)).expect("a tile").last_drawn = 1;
        }
        assert_eq!(textures.free_layer(), u32::try_from(layers / 2).ok(), "the stalest tile not drawn now is let go");

        // Every tile drawn in this frame: none is let go.
        let mut textures = MapTextures::default();
        for index in 0..layers
        {
            textures.store((0, index, 0), [1, 1], tile.clone()).expect("a free layer");
        }
        textures.frame = 1;
        for drawn in textures.tiles.values_mut()
        {
            drawn.last_drawn = 1;
        }
        assert_eq!(textures.free_layer(), None, "every tile is drawn in this frame");

        // A tile of the picture before is let go before one of this picture, when both were not drawn now.
        let mut textures = MapTextures::default();
        for index in 0..layers
        {
            textures.store((0, index, 0), [1, 1], tile.clone()).expect("a free layer");
        }
        for drawn in textures.tiles.values_mut()
        {
            drawn.last_drawn = 3;
        }
        let mut moved = textures.tiles.remove(&(0, 0, 0)).expect("a tile");
        moved.last_drawn = 4;
        textures.before = Some(Before { tiles: BTreeMap::from([((0, 0, 0), moved)]), since: None });
        textures.frame = 5;
        assert_eq!(textures.free_layer(), Some(0), "the tile of the picture before lets go first");
    }
    #[test]
    fn cached_reads_can_pass_a_full_render_queue()
    {
        let mut easel = Easel::default();
        for column in 0..PAINTED_AT_ONCE
        {
            easel.begun.insert((0, column, 0), Arc::new(AtomicBool::new(true)));
        }
        assert!(!easel.has_room(false));
        assert!(easel.has_room(true));
        for column in 0..READ_AT_ONCE
        {
            easel.begun.insert((0, column, 1), Arc::new(AtomicBool::new(true)));
            easel.reading.insert((0, column, 1));
        }
        assert!(!easel.has_room(true));
        easel.begun.remove(&(0, 0, 0));
        assert!(easel.has_room(false));
    }

    #[test]
    fn zooming_out_keeps_only_the_previous_detail_inside_the_missing_tile()
    {
        let mut textures = MapTextures { frame: 5, ..MapTextures::default() };
        let tile = |layer, size| return UploadedTile { layer, size, last_drawn: 4, token: 0 };
        textures.tiles.insert((1, 3, 0), tile(0, [100, 510]));
        textures.tiles.insert((0, 4, 3), tile(1, [510; 2]));
        textures.tiles.insert((0, 6, 0), tile(2, [200, 510]));
        textures.tiles.insert((1, 1, 0), tile(3, [510; 2]));
        let mut parts = Vec::new();
        textures.keep_detail((2, 1, 0), &mut parts);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].rect, [765.0, 0.0, 815.0, 255.0]);
        assert_eq!(parts[1].rect, [510.0, 382.5, 637.5, 510.0]);
        assert_eq!(textures.visible_tiles(), [0, 0]);
        assert_eq!(textures.tiles[&(1, 3, 0)].last_drawn, 5);
        assert_eq!(textures.tiles[&(1, 1, 0)].last_drawn, 4);
        textures.tiles.insert((2, 1, 0), tile(4, [510; 2]));
        parts.clear();
        textures.keep_detail((2, 1, 0), &mut parts);
        assert!(parts.is_empty());
    }

    #[test]
    fn only_visible_requests_keep_a_queued_tile_alive()
    {
        let mut easel = Easel::default();
        let key = (0, 15, 29);
        let active = Arc::new(AtomicBool::new(true));
        easel.begun.insert(key, active.clone());
        easel.wanted.insert(key);
        easel.new_frame();
        assert!(active.load(Ordering::Relaxed));
        easel.new_frame();
        assert!(!active.load(Ordering::Relaxed));
    }
