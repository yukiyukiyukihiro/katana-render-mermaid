use super::HostProcess;
impl HostProcess {
    pub(in crate::markdown::mermaid_renderer::node) fn terminate_for_test(
        &mut self,
    ) -> std::io::Result<()> {
        self.child.kill()?;
        self.child.wait()?;
        Ok(())
    }
}
