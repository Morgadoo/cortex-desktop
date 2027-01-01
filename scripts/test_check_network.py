"""What scripts/check-network.py takes for a connection made outside a pass of the egress gate."""

import importlib.util
import pathlib
import unittest

spec = importlib.util.spec_from_file_location(
    "check_network", pathlib.Path(__file__).with_name("check-network.py")
)
check_network = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check_network)


class OwnConnections(unittest.TestCase):
    def test_a_client_or_a_socket_of_its_own_is_found(self):
        for line in [
            "let client = reqwest::Client::new();",
            "let page = reqwest::get(url).await?;",
            "use reqwest::{Client, Method};",
            "let client = Client::builder().build()?;",
            'let client = crate::support::http::client("", agent, None)?;',
            "let http = rig_reqwest::shared();",
            "let model = OpenAIConfig::from_env()?;",
            "let (ws, _) = tokio_tungstenite::connect_async(url).await?;",
            "let stream = TcpStream::connect((host, port)).await?;",
        ]:
            self.assertTrue(check_network.OWN.search(line), line)

    def test_what_is_sent_with_a_pass_is_not_and_asks_the_gate(self):
        for line in [
            "let pass = Pass::new(config_dir, Purpose::Speech);",
            "let client = crate::chat::egress::only_here().client(&url, WAIT)?;",
        ]:
            self.assertFalse(check_network.OWN.search(line), line)
            self.assertTrue(check_network.CLIENT.search(line), line)
            self.assertTrue(check_network.GATE.search(line), line)

    def test_a_connection_opened_with_a_pass_asks_the_gate(self):
        self.assertTrue(check_network.GATE.search("let tcp = pass.connect(host, host, port).await;"))
        self.assertFalse(check_network.GATE.search("let tcp = http::connect(host, port).await;"))


if __name__ == "__main__":
    unittest.main()
