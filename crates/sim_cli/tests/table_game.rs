use sim_core::{
    Agent, ISLAND, Sim, State,
    table_game::{OFFER, TableStatus},
};

fn from_save(sim: &Sim) -> (State, Vec<Agent>) {
    let bytes = serde_json::to_vec(&sim.save_view()).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[test]
fn table_game_scores_once_after_resume_and_leaves_quits_unfinished() {
    let mut live = Sim::new(42, ISLAND);
    let checkpoint = (4..=8 * 1440)
        .step_by(4)
        .find(|&minute| {
            live.advance(minute);
            live.table_game()
                .is_some_and(|game| game.status == TableStatus::Playing && game.last_move.is_some())
        })
        .expect("two residents choose a game through normal leisure offers");

    let active = live.table_game().unwrap();
    let (state, agents) = from_save(&live);
    let mut resumed = Sim::restore(state.clone(), agents.clone()).unwrap();
    let mut leaving = agents;
    leaving[active.players[0].unwrap()].end = checkpoint + 1;
    let mut interrupted = Sim::restore(state, leaving).unwrap();
    interrupted.advance(checkpoint + 1);
    let stopped = interrupted.table_game().unwrap();
    assert_eq!(stopped.status, TableStatus::Unfinished);
    assert_eq!(stopped.board, active.board);

    let finished_at = (checkpoint + 1..=checkpoint + 36)
        .find(|&minute| {
            live.advance(minute);
            resumed.advance(minute);
            assert_eq!(live.table_game(), resumed.table_game());
            !live.table_game().unwrap().status.live()
        })
        .expect("the board resolves within nine moves");
    let result = live.table_game().unwrap();
    match result.status {
        TableStatus::Won { side, line } => {
            assert!(line.iter().all(|&cell| result.board[cell] == Some(side)))
        }
        TableStatus::Draw => assert!(result.board.iter().all(Option::is_some)),
        status => panic!("expected a scored board, got {status:?}"),
    }

    let (state, agents) = from_save(&resumed);
    let mut replay = Sim::restore(state, agents).unwrap();
    replay.advance(finished_at + 20);
    assert_eq!(
        replay
            .table_game()
            .filter(|g| g.players == result.players && !g.status.live()),
        None
    );
    let results = |sim: &Sim| {
        sim.state()
            .events
            .iter()
            .filter(|e| {
                e.time > checkpoint
                    && e.system == OFFER
                    && matches!(e.kind.as_str(), "won" | "draw")
            })
            .map(|e| (e.id, e.actor, e.peer, e.detail.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(results(&live).len(), 1);
    assert_eq!(results(&live), results(&replay));
    assert!(results(&interrupted).is_empty());
}
