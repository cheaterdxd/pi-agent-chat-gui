use super::*;

#[test]
fn charges_survive_both_mailboxes_deferred_envelopes_and_writer_queues() {
    let global = TransportBudget::default();
    let connection = global.connection();
    let input = Mailbox::new(connection.clone());
    let output = Mailbox::new(connection.clone());
    input
        .lock()
        .unwrap()
        .push(Event::Record(json!({"synthetic":"retained"})), 100);
    assert_eq!(global.usage(), ([100, 0], [1, 0]));
    let record = input.lock().unwrap().take().unwrap();
    assert_eq!(global.usage(), ([100, 0], [1, 0]));
    output.lock().unwrap().forward(record);
    let (commands, receiver) = mpsc::sync_channel(32);
    let mut bridge = Bridge {
        generation: 9,
        commands,
        budget: connection,
        events: output,
        stop: Arc::new(AtomicBool::new(false)),
        worker: None,
        serial: 0,
    };
    let deferred = bridge.poll_limit(1);
    assert_eq!(deferred[0].generation, 9);
    assert_eq!(global.usage(), ([100, 0], [1, 0]));
    bridge.request(json!({"type":"synthetic-command"})).unwrap();
    let outbound = receiver.try_recv().unwrap();
    let before_writer = global.usage();
    let (writer, writer_rx) = mpsc::sync_channel(32);
    writer
        .try_send(outbound)
        .unwrap_or_else(|_| panic!("synthetic writer full"));
    assert_eq!(global.usage(), before_writer);
    drop(writer_rx); // A failed/closed writer releases retained outgoing records.
    assert_eq!(global.usage(), ([100, 0], [1, 0]));
    drop(deferred);
    assert_eq!(global.usage(), ([0, 0], [0, 0]));
    drop(receiver);
    assert!(bridge.request(json!({"type":"failed-enqueue"})).is_err());
    assert_eq!(global.usage(), ([0, 0], [0, 0]));
}

#[test]
fn mailbox_saturation_retains_a_fault_and_releases_all_charges_on_drop() {
    let global = TransportBudget::default();
    let input = Mailbox::new(global.connection());
    for _ in 0..2049 {
        input
            .lock()
            .unwrap()
            .push(Event::Record(json!({"type":"synthetic"})), 1);
    }
    assert_eq!(global.usage(), ([2048, 0], [2048, 0]));
    let mut mailbox = input.lock().unwrap();
    for _ in 0..2048 {
        assert!(matches!(mailbox.take().unwrap().value, Event::Record(_)));
    }
    assert!(matches!(mailbox.take().unwrap().value, Event::Fault(_)));
    assert!(mailbox.take().is_none());
    assert_eq!(global.usage(), ([0, 0], [0, 0]));
}
