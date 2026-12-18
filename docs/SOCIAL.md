# Watching social life

From the repository root, run a month and print the social ledger:

```sh
cargo run --release -p sim_cli -- --seed 42 --days 30 --social --limit 5
```

Add `--follow "Name"` to filter the ledger details by all or part of a resident’s name. This can include quarrels they heard about or passed on. The totals at the top still cover the whole island. `--limit 5` shows up to five falling-outs, five new friendships, and five friend circles.

## Follow a falling-out

Start with one quarrel in the ledger. It shows what set it off, who each resident blamed, how the story traveled, and whether they made up. A disagreement or complaint can turn into a quarrel. A favor left unreturned for at least a week can also come up in a conversation and sour the relationship.

After a falling-out, both residents lose trust and any friendship between them ends. They tend to choose other people when looking for company. If one approaches before cooling off, the exchange is turned down. Once ready, they give the other person more priority and may try to make amends when they share a room. If the apology is refused, the person who tried has to wait again. Someone who trusts both and has heard about the quarrel can urge one of them to make up, shaving two days off that resident’s wait. An accepted apology ends the quarrel between the two and rebuilds some trust.

Residents who meet often and trust each other can become friends. They favor each other as conversation partners when they’re in the same place and are a little more likely to offer help.

## Follow the news

The people involved know what happened firsthand, and up to four others in the room may notice. In an accepted conversation, each resident may share one piece of news about someone the listener knows. A resident can pass on the same firsthand account up to three times, or a secondhand account once. Stories are eligible for retelling for six days. Each resident keeps at most ten stories and clears out those at least three weeks old when learning news.

Check who tells the story, whom they blame, and whether the listener believes them. A secondhand retelling can switch who gets blamed. The listener’s confidence depends in part on how much they trust the teller, and a story they believe can change how much they trust the people in it. News that the two made up travels the same way. A resident who learns they reconciled drops the old quarrel story, while others can still have it.

## What the ledger covers

Quarrels start with sharp words or unpaid favors. The ledger also tracks social news such as help, gifts, friendships, and reconciliations. Weather and meal closure notices have their own channels. Friendship affects encounters in the same place. The circles at the end show who is connected by friendships.

## Source and tests

- [Conversation and partner choice](../crates/sim_core/src/social.rs)
- [Quarrels, reconciliation, and news](../crates/sim_core/src/affairs.rs), including `a_quarrel_keeps_two_apart_until_it_is_made_up` and `news_spreads_by_mouth_without_everyone_knowing`
- [Ledger output](../crates/sim_cli/src/social.rs), including `the_ledger_says_only_what_the_kernel_recorded` and `a_saved_month_resumes_into_the_same_social_life`
