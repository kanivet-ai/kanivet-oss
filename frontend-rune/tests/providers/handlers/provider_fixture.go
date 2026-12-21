// Compiled only in the throw-away integration build, never in the app.
package handlers

import (
	"context"
	"github.com/kanivet/backend/internal/cloud"
	"github.com/kanivet/backend/internal/websocket/core"
)

type fakeDiscovery struct{}

func FixtureDiscovery() core.MessageHandler { return newCloudDiscoveryHandler(fakeDiscovery{}) }
func (fakeDiscovery) DiscoverClustersStreaming(ctx context.Context, req cloud.DiscoverRequest, events chan<- cloud.DiscoveryEvent) {
	defer close(events)
	if req.SSOStartURL == "https://example.invalid/start" && req.Provider == cloud.ProviderAWS && len(req.AccountIDs) == 1 && req.AccountIDs[0] == "123" && req.Region == "" {
		for _, id := range []string{"north", "south"} {
			row := cloud.DiscoveredCluster{ID: id, Name: id, Provider: req.Provider, Region: "region-2", AccountID: "123", AvailableRoles: []string{"viewer", "operator"}, AccessChecked: true, HasAccess: true}
			events <- cloud.DiscoveryEvent{Type: cloud.DiscoveryEventCluster, Cluster: &row}
		}
		events <- cloud.DiscoveryEvent{Type: cloud.DiscoveryEventComplete}
		return
	}
	if (req.Provider == cloud.ProviderAWS && req.Profile != "test-eks") || (req.Provider == cloud.ProviderAzure && req.Subscription != "test-aks") || (req.Provider == cloud.ProviderGCP && req.ProjectID != "test-gke") {
		events <- cloud.DiscoveryEvent{Type: cloud.DiscoveryEventError, Error: "wrong provider scope"}
		return
	}
	name := "sample-" + string(req.Provider)
	events <- cloud.DiscoveryEvent{Type: cloud.DiscoveryEventCluster, Cluster: &cloud.DiscoveredCluster{
		Provider: req.Provider, ID: name, Name: name, Region: "region-1", AccountID: "test-aks", ResourceGroup: "test-rg", ProjectID: req.ProjectID, Profile: req.Profile, Status: "ACTIVE",
	}}
	events <- cloud.DiscoveryEvent{Type: cloud.DiscoveryEventStatusUpdate, Cluster: &cloud.DiscoveredCluster{ID: name, HasAccess: true, AccessChecked: true}}
	events <- cloud.DiscoveryEvent{Type: cloud.DiscoveryEventComplete}
}
