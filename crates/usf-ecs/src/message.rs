use core::{marker::PhantomData, ops::Deref};

/// A typed USF message payload. The wrapper, not `T`, is registered by the ECS.
#[repr(transparent)]
pub struct Message<T>(pub(crate) T);

impl<T> Message<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }
    pub fn into_inner(self) -> T {
        self.0
    }
}
impl<T: Send + Sync + 'static> bevy_ecs::message::Message for Message<T> {}

/// Identity assigned to one write into a typed message queue.
pub struct MessageId<T> {
    sequence: usize,
    marker: PhantomData<fn() -> T>,
}

impl<T> MessageId<T> {
    fn new(sequence: usize) -> Self {
        Self {
            sequence,
            marker: PhantomData,
        }
    }

    /// Monotonic write order within this message type's queue.
    pub fn sequence(self) -> usize {
        self.sequence
    }
}

impl<T> Copy for MessageId<T> {}
impl<T> Clone for MessageId<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> PartialEq for MessageId<T> {
    fn eq(&self, other: &Self) -> bool {
        self.sequence == other.sequence
    }
}
impl<T> Eq for MessageId<T> {}
impl<T> PartialOrd for MessageId<T> {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for MessageId<T> {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.sequence.cmp(&other.sequence)
    }
}
impl<T> core::hash::Hash for MessageId<T> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.sequence.hash(state);
    }
}

/// Reads each message once per reader system.
#[derive(bevy_ecs::system::SystemParam)]
pub struct MessageReader<'w, 's, T: Send + Sync + 'static> {
    inner: bevy_ecs::message::MessageReader<'w, 's, Message<T>>,
}
impl<'w, 's, T: Send + Sync + 'static> MessageReader<'w, 's, T> {
    pub fn read(&mut self) -> impl Iterator<Item = &T> + '_ {
        self.inner.read().map(|message| &message.0)
    }
    /// Read unread messages with their queue-local IDs.
    pub fn read_with_id(&mut self) -> impl Iterator<Item = (&T, MessageId<T>)> + '_ {
        self.inner
            .read_with_id()
            .map(|(message, id)| (&message.0, MessageId::new(id.id)))
    }
    /// Number of unread messages currently available to this reader.
    pub fn len(&self) -> usize {
        self.inner.len()
    }
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
    /// Mark every currently available message as read for this reader.
    pub fn clear(&mut self) {
        self.inner.clear();
    }
}

/// Reads typed messages and skips the system when none are unread.
///
/// This is the message-side counterpart to [`crate::Populated`]: it uses the
/// same persistent reader cursor as [`MessageReader`], while the scheduler
/// validates that the reader has at least one message before running the
/// system.
#[derive(bevy_ecs::system::SystemParam)]
pub struct PopulatedMessageReader<'w, 's, T: Send + Sync + 'static> {
    inner: bevy_ecs::message::PopulatedMessageReader<'w, 's, Message<T>>,
}

impl<'w, 's, T: Send + Sync + 'static> PopulatedMessageReader<'w, 's, T> {
    /// Read unread messages in queue order.
    pub fn read(&mut self) -> impl Iterator<Item = &T> + '_ {
        self.inner.read().map(|message| &message.0)
    }

    /// Read unread messages with their queue-local IDs.
    pub fn read_with_id(&mut self) -> impl Iterator<Item = (&T, MessageId<T>)> + '_ {
        self.inner
            .read_with_id()
            .map(|(message, id)| (&message.0, MessageId::new(id.id)))
    }

    /// Number of unread messages currently available to this reader.
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Mark every currently available message as read for this reader.
    pub fn clear(&mut self) {
        self.inner.clear();
    }
}

/// Writes typed messages into the app's registered message queue.
#[derive(bevy_ecs::system::SystemParam)]
pub struct MessageWriter<'w, T: Send + Sync + 'static> {
    inner: bevy_ecs::message::MessageWriter<'w, Message<T>>,
}
impl<T: Send + Sync + 'static> MessageWriter<'_, T> {
    pub fn write(&mut self, value: T) -> MessageId<T> {
        MessageId::new(self.inner.write(Message::new(value)).id)
    }
    pub fn write_batch(&mut self, values: impl IntoIterator<Item = T>) -> Vec<MessageId<T>> {
        self.inner
            .write_batch(values.into_iter().map(Message::new))
            .map(|id| MessageId::new(id.id))
            .collect()
    }
    pub fn write_default(&mut self) -> MessageId<T>
    where
        T: Default,
    {
        self.write(T::default())
    }
}

impl<T> Deref for Message<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
