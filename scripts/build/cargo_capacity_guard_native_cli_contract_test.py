#!/usr/bin/env python3
import unittest

from cli_contract_admission import AdmissionTests
from cli_contract_exports import EnvironmentTests
from cli_contract_artifacts import ArtifactsTests
from cli_contract_process import ProcessTests
from cli_contract_cleanup import CleanupTests


if __name__ == "__main__":
    unittest.main()
