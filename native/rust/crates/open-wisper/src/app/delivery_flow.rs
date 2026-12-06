use super::*;

impl App {
    pub(super) fn complete(&mut self, generation: Generation, result: wisper_core::Transcription) {
        if !self.coordinator.transcription_ready(generation) {
            return;
        }
        self.last_run = Some((result.elapsed, result.peak_rss_bytes));
        self.transcript = result.text;
        self.message = "Ready for Review / Copy. Automatic insertion is off.".into();
        self.review_reason = None;
        if self.settings.automatic_insertion && self.coordinator.authorize_delivery(generation) {
            let start = match self.target.take() {
                Some(Ok(target)) => target.deliver(&self.transcript, &self.delivery_cancel),
                Some(Err(reason)) => DeliveryStart::Complete(DeliveryOutcome::Review(reason)),
                None => DeliveryStart::Complete(DeliveryOutcome::Review(
                    ReviewReason::TargetUnavailable,
                )),
            };
            match start {
                DeliveryStart::Complete(outcome) => self.finish_delivery(outcome),
                DeliveryStart::Pending(delivery) => {
                    self.pending_delivery = Some((generation, delivery));
                    self.message = "Paste requested. Waiting briefly for the clipboard reader; check the destination before inserting again.".into();
                    self.feedback_until = None;
                }
            }
        } else {
            self.target = None;
            self.feedback_until = None;
        }
        if self.page != Page::Settings {
            self.page = Page::Review;
            self.render();
        }
        self.refresh();
    }

    pub(super) fn poll_delivery(&mut self) {
        let result = self
            .pending_delivery
            .as_mut()
            .and_then(|(generation, delivery)| {
                delivery.poll().map(|outcome| (*generation, outcome))
            });
        if let Some((generation, outcome)) = result {
            self.pending_delivery = None;
            if self.coordinator.generation() == Some(generation) && !self.quitting {
                self.finish_delivery(outcome);
                self.refresh();
            }
        }
    }

    fn finish_delivery(&mut self, outcome: DeliveryOutcome) {
        match outcome {
            DeliveryOutcome::InsertionRequested => {
                self.message = "Insertion requested. Check the destination before inserting again. These words remain available in Review.".into();
                self.feedback_until = Some(Instant::now() + Duration::from_millis(1800));
            }
            DeliveryOutcome::Review(reason) => {
                self.review_reason = Some(reason);
                self.message = policy::review_presentation(reason).message.into();
                self.feedback_until = None;
            }
        }
    }
}
