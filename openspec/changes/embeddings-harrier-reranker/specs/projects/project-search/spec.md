# Spec Delta

## ADDED Requirements

### Requirement: Project results are reranked only on this computer
When a reranker that runs on this computer is available, `search_project` SHALL rerank the fused results before keeping the best ones. It SHALL NOT send project results to a reranker that runs elsewhere, and without a local reranker it SHALL keep the fused order.

#### Scenario: A local reranker
- **WHEN** a reranker on this computer is set up and scores a result highest
- **THEN** that result comes first

#### Scenario: A remote reranker
- **WHEN** the only reranker set up is a cloud service
- **THEN** no project result is sent to it and the fused order stands
