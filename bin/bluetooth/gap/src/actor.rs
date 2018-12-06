
trait Actor {
    type Message;

/*
   Could have this be Envelope<Message>, to allow some standard
   headers.

   Could do it via message traits ala Actix

   What about types responders? What do I send as the message target?

   Perhaps just route via oneshot channels?
   */
    fn update(&mut self, msg: Message);
}

// This could be a stream to run until exhaustion?
fn runActor<A : Actor>(a: A, msgs: Receiver<A::Message>)

fn spawnActor<A : Actor>(a: A) -> Sender<A::Message) {
    let (sender, receiver) = mpsc::new();
    runActor(a, receiver);
    sender
}

impl Actor for HostDispatcher {
    type Message = HostDispatcherMessage;

    fn update(&mut self, msg: HostDispatcherMessage) {
        match msg {
            StartDiscovery(sender) => sender.push(self.startDiscovery())
            StopDiscovery(sender) => sender.push(self.stopDiscoery())
        }
    }
}

fn newHostDispatcher() {
    let hd = HostDispatcher()
    spawnActor(hd)
}
