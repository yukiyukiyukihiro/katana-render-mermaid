use serde_json::json;

pub(super) fn assert_selected_metrics(
    path: &str,
    metric_labels: &[&str],
    envelope: &serde_json::Value,
) -> Result<(), String> {
    if envelope["svgMetricObservationMode"] != "selected"
        || envelope["svgMetricLabels"] != json!(metric_labels)
    {
        return Err(format!("selected metric mode changed for {path}"));
    }
    let observations = envelope["svgFontMetricObservations"]
        .as_array()
        .ok_or("selected metric observations are not an array")?;
    selected_metric_counts_match(envelope, observations.len(), path)?;
    assert_selected_labels(metric_labels, observations)
}

fn selected_metric_counts_match(
    envelope: &serde_json::Value,
    unique_count: usize,
    path: &str,
) -> Result<(), String> {
    let selected_calls = envelope["selectedMetricCalls"]
        .as_u64()
        .ok_or("selected metric call count is missing")?;
    let duplicate_calls = envelope["selectedMetricDuplicateCalls"]
        .as_u64()
        .ok_or("selected metric duplicate count is missing")?;
    if selected_calls != unique_count as u64 + duplicate_calls {
        return Err(format!("selected metric counts changed for {path}"));
    }
    Ok(())
}

fn assert_selected_labels(
    metric_labels: &[&str],
    observations: &[serde_json::Value],
) -> Result<(), String> {
    for label in metric_labels {
        if !observations.iter().any(|observation| {
            observation["args"]
                .get(0)
                .and_then(serde_json::Value::as_str)
                == Some(*label)
        }) {
            return Err(format!("selected metric label was not observed: {label}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod error_tests {
    use super::assert_selected_metrics;
    use serde_json::json;

    #[test]
    fn rejects_changed_metric_mode() {
        let result = assert_selected_metrics(
            "mode-mismatch",
            &["label"],
            &json!({
                "svgMetricObservationMode": "all",
                "svgMetricLabels": ["label"],
            }),
        );
        assert_eq!(
            result,
            Err("selected metric mode changed for mode-mismatch".to_string())
        );
    }

    #[test]
    fn rejects_changed_metric_counts() {
        let result = assert_selected_metrics(
            "count-mismatch",
            &["label"],
            &json!({
                "svgMetricObservationMode": "selected",
                "svgMetricLabels": ["label"],
                "svgFontMetricObservations": [{"args": ["label"]}],
                "selectedMetricCalls": 2,
                "selectedMetricDuplicateCalls": 0,
            }),
        );
        assert_eq!(
            result,
            Err("selected metric counts changed for count-mismatch".to_string())
        );
    }

    #[test]
    fn rejects_unobserved_metric_labels() {
        let result = assert_selected_metrics(
            "label-mismatch",
            &["expected"],
            &json!({
                "svgMetricObservationMode": "selected",
                "svgMetricLabels": ["expected"],
                "svgFontMetricObservations": [{"args": ["observed"]}],
                "selectedMetricCalls": 1,
                "selectedMetricDuplicateCalls": 0,
            }),
        );
        assert_eq!(
            result,
            Err("selected metric label was not observed: expected".to_string())
        );
    }
}
